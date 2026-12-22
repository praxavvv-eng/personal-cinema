//! Adapted from Valor shell_app::fetch_tmdb_series_info and its movie picker.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    path::PathBuf,
    sync::{
        mpsc::{self, Receiver, Sender},
        Arc,
    },
    time::{Duration, Instant},
};
use valor_core::Database;
use valor_library::catalog::{Group, Video};
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TmdbEpisodeDetail {
    pub title: String,
    pub air_date: String,
    pub runtime_mins: Option<u32>,
    pub vote_average: f32,
    pub overview: String,
    #[serde(default)]
    pub still_path: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
pub struct TmdbSeriesInfo {
    pub tmdb_id: u64,
    pub name: String,
    pub media_type: String,
    pub release_year: String,
    pub vote_average: f32,
    pub overview: String,
    pub genres: Vec<String>,
    pub total_seasons: u32,
    pub total_episodes: u32,
    #[serde(default)]
    pub title_logo: Option<String>,
    #[serde(default)]
    pub cast: Vec<String>,
    #[serde(default)]
    pub runtime: Option<u32>,
    #[serde(default)]
    pub enriched: bool,
    pub poster: Option<String>,
    pub backdrop: Option<String>,
    pub seasons: BTreeMap<u32, u32>,
    pub episodes: BTreeMap<u32, BTreeMap<u32, TmdbEpisodeDetail>>,
}
impl TmdbSeriesInfo {
    pub fn season(&self, v: &Video) -> Option<u32> {
        v.name.season.or_else(|| {
            let ep = v.name.ep?;
            (self.total_seasons == 1
                && ep > 0
                && self
                    .seasons
                    .get(&1)
                    .is_some_and(|n| v.name.end.unwrap_or(ep) <= *n))
            .then_some(1)
        })
    }
}
fn details(kind: &str, title: &str, detail_json: &Value) -> Option<TmdbSeriesInfo> {
    let tv = kind == "tv";
    let tmdb_id = detail_json["id"].as_u64()?;
    let mut info = TmdbSeriesInfo {
        tmdb_id,
        name: detail_json
            .get(if tv { "name" } else { "title" })
            .and_then(|v| v.as_str())
            .unwrap_or(title)
            .to_string(),
        media_type: kind.to_string(),
        release_year: detail_json
            .get(if tv { "first_air_date" } else { "release_date" })
            .and_then(|v| v.as_str())
            .and_then(|d| d.get(..4))
            .unwrap_or_default()
            .to_string(),
        vote_average: detail_json
            .get("vote_average")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0) as f32,
        overview: detail_json
            .get("overview")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_string(),
        genres: detail_json
            .get("genres")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|g| g.get("name").and_then(|n| n.as_str()).map(String::from))
                    .take(4)
                    .collect()
            })
            .unwrap_or_default(),
        total_seasons: detail_json
            .get("number_of_seasons")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32,
        total_episodes: detail_json
            .get("number_of_episodes")
            .and_then(|v| v.as_u64())
            .unwrap_or(0) as u32,

        enriched: true,
        runtime: detail_json["runtime"]
            .as_u64()
            .or_else(|| detail_json["episode_run_time"][0].as_u64())
            .map(|x| x as u32),
        cast: detail_json["credits"]["cast"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|c| c["name"].as_str().map(str::to_owned))
            .take(7)
            .collect(),
        title_logo: detail_json["images"]["logos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l["file_path"].as_str().is_some_and(|s| s.ends_with(".png")))
            .max_by_key(|l| l["iso_639_1"] == "en")
            .and_then(|l| l["file_path"].as_str().map(str::to_owned)),
        poster: detail_json["poster_path"].as_str().map(String::from),
        backdrop: detail_json["backdrop_path"].as_str().map(String::from),
        ..Default::default()
    };
    for s in detail_json["seasons"].as_array().into_iter().flatten() {
        if let (Some(sn), Some(n)) = (s["season_number"].as_u64(), s["episode_count"].as_u64()) {
            info.seasons.insert(sn as u32, n as u32);
        }
    }
    Some(info)
}
fn season_data(json: &Value) -> Option<BTreeMap<u32, TmdbEpisodeDetail>> {
    let mut episodes = BTreeMap::new();
    for ep in json["episodes"].as_array()? {
        if let Some(ep_num) = ep["episode_number"].as_u64() {
            let detail = TmdbEpisodeDetail {
                still_path: ep["still_path"].as_str().map(str::to_owned),
                title: ep
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                air_date: ep
                    .get("air_date")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
                runtime_mins: ep.get("runtime").and_then(|v| v.as_u64()).map(|r| r as u32),
                vote_average: ep
                    .get("vote_average")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0) as f32,
                overview: ep
                    .get("overview")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default()
                    .to_string(),
            };

            episodes.insert(ep_num as u32, detail);
        }
    }
    Some(episodes)
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Hit {
    pub id: u64,
    pub title: String,
    pub year: String,
    pub overview: String,
}
fn search(json: &Value, tv: bool) -> Vec<Hit> {
    json["results"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|v| {
            Some(Hit {
                id: v["id"].as_u64()?,
                title: v[if tv { "name" } else { "title" }].as_str()?.to_owned(),
                year: v[if tv { "first_air_date" } else { "release_date" }]
                    .as_str()
                    .and_then(|d| d.get(..4))
                    .unwrap_or_default()
                    .into(),
                overview: v["overview"].as_str().unwrap_or_default().into(),
            })
        })
        .collect()
}
fn unique(hits: &[Hit], title: &str, year: Option<u32>) -> Option<u64> {
    let norm = |s: &str| {
        s.to_lowercase()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
    };
    let matches: Vec<_> = hits
        .iter()
        .filter(|h| norm(&h.title) == norm(title) && year.is_none_or(|y| y.to_string() == h.year))
        .collect();
    if matches.len() == 1 {
        Some(matches[0].id)
    } else {
        None
    }
}
pub enum Request {
    Library(Vec<Group>),
    Find(Group, String),
    Choose(Group, u64),
    Refresh(Group),
}
pub enum Update {
    Info(String, Arc<TmdbSeriesInfo>),
    Choices(String, Vec<Hit>),
    Error(String, String),
}
pub type ResultT<T> = Result<T, &'static str>;
fn http() -> ureq::Agent {
    // Rustls registers the sole compiled provider for ureq before the first request.
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .timeout_global(Some(Duration::from_secs(9)))
        .build()
        .into()
}
struct Client {
    agent: ureq::Agent,
    token: String,
    delay: Instant,
}
impl Client {
    fn get(&mut self, path: &str) -> ResultT<Value> {
        if self.token.is_empty() {
            return Err("Set a TMDB key in Settings to match titles.");
        }
        if self.delay > Instant::now() {
            return Err("Metadata paused. Try again in a little while.");
        }
        for attempt in 0..=2 {
            std::thread::sleep(Duration::from_millis(160 * (1 << attempt)));
            let mut url = format!("https://api.themoviedb.org/3/{path}");
            if (path.starts_with("tv/") || path.starts_with("movie/"))
                && path.matches('/').count() == 1
            {
                url.push_str("?append_to_response=credits,images&include_image_language=en,null");
            }
            let key = self.token.len() == 32 && self.token.bytes().all(|b| b.is_ascii_hexdigit());
            if key {
                url.push(if url.contains('?') { '&' } else { '?' });
                url.push_str("api_key=");
                url.push_str(&self.token)
            }
            let mut req = self.agent.get(&url);
            if !key {
                req = req.header("Authorization", format!("Bearer {}", self.token));
            }
            let Ok(mut response) = req.call() else {
                continue;
            };
            match response.status().as_u16() {
                200 => {
                    return response
                        .body_mut()
                        .with_config()
                        .limit(6_000_000)
                        .read_to_vec()
                        .ok()
                        .and_then(|s| serde_json::from_slice(&s).ok())
                        .ok_or("Incomplete metadata response.")
                }
                401 | 403 => {
                    self.delay = Instant::now() + Duration::from_secs(300);
                    return Err("Check your TMDB credential in Settings.");
                }
                429 => {
                    let wait = response
                        .headers()
                        .get("retry-after")
                        .and_then(|s| s.to_str().ok()?.parse::<u64>().ok())
                        .unwrap_or(60);
                    self.delay = Instant::now() + Duration::from_secs(wait.clamp(5, 86400));
                    return Err("TMDB rate limit reached. Try again later.");
                }
                500..=599 => continue,
                _ => return Err("No details found. Try matching again."),
            }
        }
        self.delay = Instant::now() + Duration::from_secs(30);
        Err("TMDB unavailable. Your local videos are still playable.")
    }
}
fn cached(db: &Database, key: &str) -> Option<(TmdbSeriesInfo, i64)> {
    let (data, at) = db.get_series_metadata_cache(key).ok()??;
    Some((serde_json::from_str(&data).ok()?, at))
}
fn resolve(
    db: &Database,
    g: &Group,
    select: Option<u64>,
    query: Option<&str>,
    refresh: bool,
    mut get: impl FnMut(&str) -> ResultT<Value>,
) -> ResultT<Update> {
    let tv = g.cat != 0;
    let kind = if tv { "tv" } else { "movie" };
    let key = &g.key;
    let now = chrono::Utc::now().timestamp();
    let previous = cached(db, key);
    let known = db
        .get_kv(&format!("id/{key}"))
        .ok()
        .flatten()
        .and_then(|s| s.parse::<u64>().ok());
    let mut id = select
        .or(known)
        .or_else(|| previous.as_ref().map(|(m, _)| m.tmdb_id));
    if id.is_none() && tv {
        let prior: HashSet<u64> = g
            .files
            .iter()
            .filter_map(|v| {
                db.get_kv(&format!("series-file/{}", v.item.fingerprint))
                    .ok()
                    .flatten()?
                    .parse()
                    .ok()
            })
            .collect();
        if prior.len() == 1 {
            id = prior.into_iter().next()
        }
    }
    if query.is_some() || id.is_none() {
        let title = query.unwrap_or(&g.title).trim();
        if title.is_empty() {
            return Err("Enter a title to search.");
        }
        let encoded: String = url::form_urlencoded::byte_serialize(title.as_bytes()).collect();
        let mut lookup = format!("search/{kind}?query={encoded}");
        if query.is_none() {
            if let Some(y) = g.year {
                lookup.push_str(&format!(
                    "&{}={y}",
                    if tv {
                        "first_air_date_year"
                    } else {
                        "primary_release_year"
                    }
                ));
            }
        }
        let old = db
            .get_series_metadata_cache(&lookup)
            .ok()
            .flatten()
            .filter(|(_, at)| now - at < 86400 && !refresh);
        let json = if let Some(v) = old.and_then(|(s, _)| serde_json::from_str(&s).ok()) {
            v
        } else {
            let value = get(&lookup)?;
            let _ = db.save_series_metadata_cache(&lookup, &value.to_string(), now);
            value
        };
        let hits = search(&json, tv);
        id = unique(&hits, title, g.year);
        if query.is_some() || id.is_none() || json["total_pages"].as_u64().unwrap_or(1) > 1 {
            return Ok(Update::Choices(key.clone(), hits));
        }
    }
    let id = id.ok_or("Choose a title.")?;
    let fps: Vec<_> = g.files.iter().map(|v| v.item.fingerprint.clone()).collect();
    if known != Some(id) {
        db.set_kv(&format!("id/{key}"), &id.to_string())
            .map_err(|_| "Could not save match.")?;
    }
    let mut changed_files = Vec::new();
    if tv {
        for fp in &fps {
            let link = format!("series-file/{fp}");
            if db.get_kv(&link).ok().flatten().as_deref() != Some(&id.to_string()) {
                changed_files.push(fp.clone());
            }
        }
    }
    if known != Some(id) {
        changed_files = fps;
    }
    if !changed_files.is_empty() {
        db.set_tmdb_matches(&changed_files, id)
            .map_err(|_| "Could not save match.")?;
        if tv {
            for fp in changed_files {
                let _ = db.set_kv(&format!("series-file/{fp}"), &id.to_string());
            }
        }
    }
    let mut prior = previous.filter(|(m, _)| m.tmdb_id == id);
    let fresh = prior
        .as_ref()
        .is_some_and(|(m, t)| m.enriched && now - *t < 7 * 86400 && !refresh);
    let mut changed = !fresh;
    let (mut info, at) = if fresh {
        prior.take().unwrap()
    } else {
        let value = get(&format!("{kind}/{id}"))?;
        let m = details(kind, &g.title, &value)
            .filter(|m| m.tmdb_id == id)
            .ok_or("Invalid TMDB title.")?;
        (m, now)
    };
    if tv {
        let mut seasons: Vec<_> = g.files.iter().filter_map(|v| info.season(v)).collect();
        seasons.sort_unstable();
        seasons.dedup();
        for sn in seasons {
            if info.episodes.contains_key(&sn) {
                continue;
            }
            let fetched = get(&format!("tv/{id}/season/{sn}"))
                .ok()
                .and_then(|value| season_data(&value));
            // A partial refresh must not erase cached stills or episode names.
            // Only the previous match for this exact TMDB id is eligible.
            if let Some(rows) = fetched.or_else(|| prior.as_mut()?.0.episodes.remove(&sn)) {
                info.episodes.insert(sn, rows);
                changed = true;
            }
        }
    }
    if changed {
        let _ = db.save_series_metadata_cache(
            key,
            &serde_json::to_string(&info).unwrap_or_default(),
            at,
        );
    }
    Ok(Update::Info(key.clone(), Arc::new(info)))
}
pub fn worker(db: Arc<Database>, ctx: egui::Context) -> (Sender<Request>, Receiver<Update>) {
    let (tx, rx) = mpsc::channel();
    let (results, updates) = mpsc::channel();
    std::thread::spawn(move || {
        let mut client = Client {
            agent: http(),
            token: String::new(),
            delay: Instant::now(),
        };
        let mut pending = Vec::new();
        loop {
            let req = if pending.is_empty() {
                match rx.recv() {
                    Ok(r) => Some(r),
                    Err(_) => break,
                }
            } else {
                match rx.try_recv() {
                    Ok(r) => Some(r),
                    Err(mpsc::TryRecvError::Disconnected) => break,
                    _ => None,
                }
            };
            let (g, id, q, refresh) = match req {
                Some(Request::Library(mut list)) => {
                    let token = crate::credentials::read();
                    if token != client.token {
                        client.token = token;
                        client.delay = Instant::now()
                    }
                    for g in &list {
                        if let Some((m, _)) = cached(&db, &g.key) {
                            let _ = results.send(Update::Info(g.key.clone(), Arc::new(m)));
                        }
                    }
                    ctx.request_repaint();
                    list.reverse();
                    pending = list;
                    continue;
                }
                Some(Request::Find(g, q)) => (g, None, Some(q), true),
                Some(Request::Choose(g, id)) => (g, Some(id), None, false),
                Some(Request::Refresh(g)) => (g, None, None, true),
                None => {
                    if client.token.is_empty() {
                        pending.clear();
                        continue;
                    }
                    let Some(g) = pending.pop() else { continue };
                    (g, None, None, false)
                }
            };
            let reply = resolve(&db, &g, id, q.as_deref(), refresh, |path| client.get(path))
                .unwrap_or_else(|e| Update::Error(g.key, e.into()));
            if results.send(reply).is_err() {
                break;
            }
            ctx.request_repaint();
        }
    });
    (tx, updates)
}
pub fn artwork(
    dir: PathBuf,
    ctx: egui::Context,
) -> (mpsc::SyncSender<String>, Receiver<(String, bool)>) {
    let (tx, rx) = mpsc::sync_channel::<String>(48);
    let (out, done) = mpsc::channel();
    std::thread::spawn(move || {
        let agent = http();
        let _ = std::fs::create_dir_all(&dir);
        for key in rx {
            if !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                continue;
            }
            let Some((size, name)) = key.split_once('_') else {
                continue;
            };
            let file = dir.join(&key);
            let good = file.is_file()
                || agent
                    .get(format!("https://image.tmdb.org/t/p/{size}/{name}"))
                    .call()
                    .ok()
                    .filter(|r| r.status().is_success())
                    .and_then(|mut r| {
                        r.body_mut()
                            .with_config()
                            .limit(5_000_000)
                            .read_to_vec()
                            .ok()
                    })
                    .is_some_and(|bytes| {
                        if image::guess_format(&bytes).is_err() {
                            return false;
                        }
                        let tmp = file.with_extension("partial");
                        std::fs::write(&tmp, bytes)
                            .and_then(|_| std::fs::rename(tmp, &file))
                            .is_ok()
                    });
            if out.send((key, good)).is_err() {
                break;
            }
            ctx.request_repaint()
        }
    });
    (tx, done)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ambiguity_and_year() {
        let hits = search(
            &serde_json::json!({"results":[{"id":1,"title":"Dune","release_date":"1984-01-01"},{"id":2,"title":"Dune","release_date":"2021-01-01"}]}),
            false,
        );
        assert_eq!(unique(&hits, "Dune", None), None);
        assert_eq!(unique(&hits, "Dune", Some(2021)), Some(2));
    }
    #[test]
    fn folder_match_is_reused_and_manual_choice_survives_restart() {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("test.db");
        let db = Database::open(&path).unwrap();
        let group = Group {
            key: "series:k:our sticky love".into(),
            cat: 2,
            title: "Our Sticky Love".into(),
            year: None,
            files: vec![],
            added: 0,
        };
        let mut n = 0;
        let result = resolve(&db, &group, None, None, false, |url| {
            if url.starts_with("search/") {
                n += 1;
                Ok(serde_json::json!({"results":[{"id":4,"name":"Our Sticky Love"}]}))
            } else {
                Ok(serde_json::json!({"id":4,"name":"Our Sticky Love"}))
            }
        })
        .unwrap();
        assert!(matches!(result, Update::Info(..)));
        assert_eq!(n, 1);
        resolve(&db, &group, Some(9), None, false, |_| {
            Ok(serde_json::json!({"id":9,"name":"Corrected"}))
        })
        .unwrap();
        drop(db);
        let db = Database::open(path).unwrap();
        assert!(
            matches!(resolve(&db,&group,None,None,false,|_|panic!("cached")).unwrap(),Update::Info(_,m) if m.tmdb_id==9)
        );
        assert!(resolve(&db, &group, None, None, true, |_| Err("offline")).is_err());
        assert_eq!(cached(&db, &group.key).unwrap().0.tmdb_id, 9);
    }
}

#[test]
fn sticky_folder_matches_once_across_new_seasons_and_remaps() {
    use valor_library::{
        catalog::{groups, Roots},
        scanner::scan_directory,
    };
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("K-Dramas");
    let show = root.join("Our Sticky Love");
    std::fs::create_dir_all(&show).unwrap();
    let db = Database::open(dir.path().join("library.sqlite")).unwrap();
    let mut roots = Roots::default();
    roots[2] = root.clone();
    let add = |path: PathBuf, index: u8| {
        std::fs::write(&path, vec![index; 512]).unwrap();
        std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(std::time::SystemTime::now() - Duration::from_secs(6))
            .unwrap();
    };
    let scan = || {
        scan_directory(&root, &db, Default::default(), Default::default(), |_| {}).unwrap();
        let data = groups(&db, &roots).unwrap();
        assert_eq!(data.len(), 1);
        data[0].clone()
    };
    for i in 1..=3 {
        add(show.join(format!("EP{i}.mkv")), i);
    }
    let g = scan();
    assert_eq!(g.files.len(), 3);
    let mut queries = Vec::new();
    let result=resolve(&db,&g,None,None,false,|url|{
 queries.push(url.to_owned());
 Ok(match url{
 "search/tv?query=Our+Sticky+Love"=>serde_json::json!({"results":[{"id":123,"name":"Our Sticky Love"}]}),
 "tv/123"=>serde_json::json!({"id":123,"name":"Our Sticky Love","number_of_seasons":1,"seasons":[{"season_number":1,"episode_count":5}]}),
 "tv/123/season/1"=>serde_json::json!({"episodes":[{"episode_number":1,"name":"Arrival","overview":"First meeting","still_path":"/first.jpg"}]}),
 _=>panic!("unexpected request {url}"),
 })
 }).unwrap();
    let Update::Info(_, m) = result else {
        panic!("expected match")
    };
    assert_eq!(m.episodes[&1][&1].title, "Arrival");
    assert_eq!(queries.len(), 3);
    let updated = resolve(&db, &g, None, None, true, |url| match url {
        "tv/123" => Ok(serde_json::json!({"id":123,"name":"Our Sticky Love","number_of_seasons":1,"seasons":[{"season_number":1,"episode_count":5}]})),
        "tv/123/season/1" => Err("offline"),
        _ => panic!("unexpected request {url}"),
    }).unwrap();
    assert!(matches!(updated, Update::Info(_, ref data) if data.episodes[&1][&1].title=="Arrival"));
    add(show.join("EP4.mkv"), 4);
    let g = scan();
    assert_eq!(m.season(&g.files[3]), Some(1));
    resolve(&db, &g, None, None, false, |_| {
        panic!("new episode must reuse match")
    })
    .unwrap();
    let telemetry = db.get_all_media_telemetry().unwrap();
    assert!(g
        .files
        .iter()
        .all(|v| telemetry[&v.item.fingerprint].tmdb_id == Some(123)));
    let corrected = resolve(&db, &g, Some(456), None, false, |url| {
        assert_eq!(url, "tv/456");
        Ok(serde_json::json!({"id":456,"name":"Other version","number_of_seasons":2}))
    })
    .unwrap();
    let Update::Info(_, m) = corrected else {
        panic!("expected manual match")
    };
    assert_eq!(m.season(&g.files[0]), None);
    let telemetry = db.get_all_media_telemetry().unwrap();
    assert!(g
        .files
        .iter()
        .all(|v| telemetry[&v.item.fingerprint].tmdb_id == Some(456)));
    db.set_kv(&format!("episode/{}", g.files[1].item.fingerprint), "[2,3]")
        .unwrap();
    let g = scan();
    resolve(&db, &g, None, None, false, |url| {
        assert_eq!(url, "tv/456/season/2");
        Ok(serde_json::json!({"episodes":[]}))
    })
    .unwrap();
}

#[test]
fn display_metadata_keeps_old_cache_readable() {
    let info=details("movie","A",&serde_json::json!({"id":1,"runtime":121,"credits":{"cast":[{"name":"Actor"}]},"images":{"logos":[{"iso_639_1":"en","file_path":"/mark.png"}]}})).unwrap();
    assert_eq!(info.runtime, Some(121));
    assert_eq!(info.title_logo.as_deref(), Some("/mark.png"));
    assert_eq!(info.cast, ["Actor"]);
    let mut old = serde_json::to_value(info).unwrap();
    for k in ["runtime", "cast", "title_logo", "enriched"] {
        old.as_object_mut().unwrap().remove(k);
    }
    let decoded: TmdbSeriesInfo = serde_json::from_value(old).unwrap();
    assert_eq!(decoded.tmdb_id, 1);
    assert!(!decoded.enriched);
}
