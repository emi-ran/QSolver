use crate::types::*;
use rusqlite::{params, Connection};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
use windows::{
    core::{w, HSTRING},
    Win32::{
        Foundation::{GetLastError, ERROR_NOT_FOUND},
        Security::Credentials::*,
        System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ},
    },
};

pub trait Keys: Send {
    fn read(&self, id: &str) -> Result<Option<String>>;
    fn write(&mut self, id: &str, key: &str) -> Result;
}
pub struct Vault;
fn target(id: &str) -> HSTRING {
    HSTRING::from(format!("com.emiran.qsolver/{id}"))
}
impl Keys for Vault {
    fn read(&self, id: &str) -> Result<Option<String>> {
        let mut ptr = std::ptr::null_mut();
        unsafe {
            if CredReadW(&target(id), CRED_TYPE_GENERIC, None, &mut ptr).is_err() {
                return if GetLastError() == ERROR_NOT_FOUND {
                    Ok(None)
                } else {
                    Err(err("storage"))
                };
            }
            let blob = std::slice::from_raw_parts(
                (*ptr).CredentialBlob,
                (*ptr).CredentialBlobSize as usize,
            );
            let key = String::from_utf8(blob.to_vec()).map_err(storage);
            CredFree(ptr.cast());
            key.map(Some)
        }
    }
    fn write(&mut self, id: &str, key: &str) -> Result {
        let mut name = target(id).to_vec();
        name.push(0);
        unsafe {
            if key.is_empty() {
                if CredDeleteW(
                    windows::core::PCWSTR(name.as_ptr()),
                    CRED_TYPE_GENERIC,
                    None,
                )
                .is_err()
                    && GetLastError() != ERROR_NOT_FOUND
                {
                    return Err(err("storage"));
                }
            } else {
                let cred = CREDENTIALW {
                    Type: CRED_TYPE_GENERIC,
                    TargetName: windows::core::PWSTR(name.as_mut_ptr()),
                    CredentialBlobSize: key.len() as u32,
                    CredentialBlob: key.as_ptr().cast_mut(),
                    Persist: CRED_PERSIST_LOCAL_MACHINE,
                    ..Default::default()
                };
                CredWriteW(&cred, 0).map_err(storage)?;
            }
        }
        Ok(())
    }
}

fn load<T: DeserializeOwned + Default>(path: &Path) -> Result<T> {
    if !path.try_exists().map_err(storage)? {
        return Ok(T::default());
    }
    let bytes = fs::read(path).map_err(storage)?;
    match serde_json::from_slice(&bytes) {
        Ok(value) => Ok(value),
        Err(_) => {
            fs::rename(path, path.with_extension(format!("{}.corrupt", uuid())))
                .map_err(storage)?;
            Ok(T::default())
        }
    }
}
fn atomic(path: &Path, value: &impl Serialize) -> Result {
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap()).map_err(storage)?;
    tmp.write_all(&serde_json::to_vec_pretty(value).map_err(storage)?)
        .map_err(storage)?;
    tmp.as_file().sync_all().map_err(storage)?;
    tmp.persist(path).map_err(storage)?;
    Ok(())
}

pub struct Store {
    dir: PathBuf,
    db: Connection,
    pub(crate) keys: Box<dyn Keys>,
    pub settings: Settings,
    pub providers: Vec<Provider>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    id: String,
    created_at: String,
    kind: Kind,
    title: String,
    subject: String,
    answers: Vec<Answer>,
    model: String,
    has_image: bool,
    duration_ms: Option<u64>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    #[serde(flatten)]
    item: Item,
    explanation: String,
    provider_name: String,
}
#[derive(Serialize)]
pub struct Page {
    items: Vec<Item>,
    total: u64,
}
#[derive(Serialize, Default)]
pub struct LegacyStatus {
    available: bool,
    keys: usize,
    solutions: usize,
}

fn fold(text: &str) -> String {
    text.replace('İ', "i").replace('I', "ı").to_lowercase()
}
fn row_item(row: &rusqlite::Row) -> rusqlite::Result<Item> {
    let read = |index| row.get::<_, String>(index);
    let decode =
        |index| serde_json::from_str(&read(index)?).map_err(|_| rusqlite::Error::InvalidQuery);
    Ok(Item {
        id: read(0)?,
        created_at: read(1)?,
        kind: decode(2)?,
        title: read(3)?,
        subject: read(4)?,
        answers: serde_json::from_str(&read(5)?).map_err(|_| rusqlite::Error::InvalidQuery)?,
        model: read(6)?,
        has_image: row.get(7)?,
        duration_ms: row.get(8)?,
    })
}
fn ordered<T>(mut items: Vec<T>, ids: Vec<String>, id_of: impl Fn(&T) -> &str) -> Result<Vec<T>> {
    let mut output = Vec::new();
    for id in ids {
        let index = items
            .iter()
            .position(|item| id_of(item) == id)
            .ok_or(err("bad_request"))?;
        output.push(items.remove(index));
    }
    if !items.is_empty() {
        return Err(err("bad_request"));
    }
    Ok(output)
}
/// The language chosen in QSolver 1, which kept it in the registry.
pub fn old_language() -> Option<Language> {
    let mut text = [0u16; 16];
    let mut size = std::mem::size_of_val(&text) as u32;
    let read = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("SOFTWARE\\QSolver"),
            w!("Language"),
            RRF_RT_REG_SZ,
            None,
            Some(text.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    if read.is_err() {
        return None;
    }
    match String::from_utf16_lossy(&text).get(..2)? {
        "tr" => Some(Language::Tr),
        "en" => Some(Language::En),
        _ => None,
    }
}
impl Store {
    pub fn open(dir: PathBuf, keys: Box<dyn Keys>) -> Result<Self> {
        fs::create_dir_all(&dir).map_err(storage)?;
        let db = Connection::open(dir.join("history.sqlite")).map_err(storage)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS history(
 id TEXT PRIMARY KEY, created TEXT, kind TEXT, title TEXT, subject TEXT, answers TEXT,
 model TEXT, image INTEGER, explanation TEXT, provider TEXT, search TEXT);
 CREATE INDEX IF NOT EXISTS newest ON history(created DESC);
 CREATE TABLE IF NOT EXISTS imported(source TEXT PRIMARY KEY);",
        )
        .map_err(storage)?;
        // Added after the first builds, so an existing history may lack it.
        if db.prepare("SELECT duration FROM history").is_err() {
            db.execute_batch("ALTER TABLE history ADD COLUMN duration INTEGER")
                .map_err(storage)?;
        }
        Ok(Self {
            settings: load(&dir.join("settings.json"))?,
            providers: load(&dir.join("providers.json"))?,
            dir,
            db,
            keys,
        })
    }
    pub fn log(&self, e: &AppError) {
        if let Ok(mut file) = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.dir.join("errors.log"))
        {
            let _ = writeln!(file, "{} {}", chrono::Utc::now().to_rfc3339(), e.code);
        }
    }
    pub fn settings(&mut self, s: Settings) -> Result<Settings> {
        atomic(&self.dir.join("settings.json"), &s)?;
        self.settings = s.clone();
        Ok(s)
    }
    fn replace(&mut self, list: Vec<Provider>) -> Result {
        atomic(&self.dir.join("providers.json"), &list)?;
        self.providers = list;
        Ok(())
    }
    pub fn provider(&self, id: &str) -> Result<&Provider> {
        self.providers
            .iter()
            .find(|p| p.input.id.as_deref() == Some(id))
            .ok_or(err("not_found"))
    }
    pub fn secret(&self, id: &str) -> Result<String> {
        self.keys.read(id)?.ok_or(err("auth"))
    }
    pub fn endpoint(
        &self,
        input: ProviderInput,
        api_key: Option<String>,
        key_id: Option<String>,
    ) -> Result<crate::api::Endpoint> {
        let mut selected = None;
        let key = if let Some(key) = api_key.filter(|k| !k.is_empty()) {
            key
        } else if let Some(id) = &input.id {
            let p = self.provider(id)?;
            if p.input.kind != input.kind
                || p.input.base_url.trim_end_matches('/') != input.base_url.trim_end_matches('/')
            {
                return Err(err("bad_request"));
            }
            let candidate = if let Some(id) = key_id {
                Some(p.keys.iter().find(|k| k.id == id).ok_or(err("not_found"))?)
            } else {
                p.keys.iter().find(|k| k.enabled)
            };
            if let Some(k) = candidate {
                selected = Some(k.id.clone());
                self.secret(&k.id)?
            } else if p.keys.is_empty() && input.kind == Api::Openai {
                String::new()
            } else {
                return Err(err("no_provider"));
            }
        } else {
            String::new()
        };
        Ok(crate::api::Endpoint {
            input,
            key,
            key_id: selected,
        })
    }
    fn append_key(&mut self, p: &mut Provider, name: String, value: &str) -> Result {
        if value.trim().is_empty() {
            return Err(err("bad_request"));
        }
        let id = uuid();
        let name = if name.trim().is_empty() {
            let label = if self.settings.language == Language::Tr {
                "Anahtar"
            } else {
                "Key"
            };
            format!("{label} {}", p.keys.len() + 1)
        } else {
            name
        };
        let hint = if value.chars().count() < 12 {
            String::new()
        } else {
            value
                .chars()
                .rev()
                .take(4)
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect()
        };
        self.keys.write(&id, value)?;
        p.keys.push(ProviderKey {
            id,
            name,
            hint,
            enabled: true,
            status: KeyStatus::Ready,
            retry_at: None,
        });
        Ok(())
    }
    fn put(&mut self, provider: Provider, added: bool) -> Result<Provider> {
        let mut list = self.providers.clone();
        if let Some(old) = list.iter_mut().find(|p| p.input.id == provider.input.id) {
            *old = provider.clone();
        } else {
            list.push(provider.clone());
        }
        if let Err(e) = self.replace(list) {
            if added {
                self.keys.write(&provider.keys.last().unwrap().id, "")?;
            }
            return Err(e);
        }
        Ok(provider)
    }
    pub fn save(&mut self, mut input: ProviderInput, api_key: Option<String>) -> Result<Provider> {
        let mut p = if let Some(id) = &input.id {
            let mut p = self.provider(id)?.clone();
            if !p.keys.is_empty()
                && (input.kind != p.input.kind
                    || input.base_url.trim_end_matches('/')
                        != p.input.base_url.trim_end_matches('/'))
            {
                return Err(err("bad_request"));
            }
            p.input = input;
            p
        } else {
            input.id = Some(uuid());
            Provider {
                input,
                keys: Vec::new(),
            }
        };
        if let Some(value) = api_key.filter(|k| !k.is_empty()) {
            self.append_key(&mut p, String::new(), &value)?;
            self.put(p, true)
        } else {
            self.put(p, false)
        }
    }
    pub fn add_key(&mut self, id: &str, name: String, key: &str) -> Result<Provider> {
        let mut p = self.provider(id)?.clone();
        self.append_key(&mut p, name, key)?;
        self.put(p, true)
    }
    pub fn update_key(
        &mut self,
        id: &str,
        key_id: &str,
        name: String,
        enabled: bool,
    ) -> Result<Provider> {
        let mut p = self.provider(id)?.clone();
        let k = p
            .keys
            .iter_mut()
            .find(|k| k.id == key_id)
            .ok_or(err("not_found"))?;
        k.name = name;
        k.enabled = enabled;
        self.put(p, false)
    }
    pub fn delete_key(&mut self, id: &str, key_id: &str) -> Result<Provider> {
        let mut p = self.provider(id)?.clone();
        let index = p
            .keys
            .iter()
            .position(|k| k.id == key_id)
            .ok_or(err("not_found"))?;
        p.keys.remove(index);
        let key = self.keys.read(key_id)?;
        self.keys.write(key_id, "")?;
        self.put(p, false).or_else(|e| {
            if let Some(value) = key {
                self.keys.write(key_id, &value)?;
            }
            Err(e)
        })
    }
    pub fn delete_provider(&mut self, id: &str) -> Result {
        let p = self.provider(id)?.clone();
        let previous = p
            .keys
            .iter()
            .map(|k| Ok((k.id.clone(), self.keys.read(&k.id)?)))
            .collect::<Result<Vec<_>>>()?;
        let mut list = self.providers.clone();
        list.retain(|other| other.input.id != p.input.id);
        let change = previous
            .iter()
            .try_for_each(|(id, _)| self.keys.write(id, ""))
            .and_then(|_| self.replace(list));
        if let Err(e) = change {
            for (id, value) in previous {
                if let Some(key) = value {
                    self.keys.write(&id, &key)?
                }
            }
            return Err(e);
        }
        Ok(())
    }
    pub fn reorder(&mut self, ids: Vec<String>) -> Result {
        self.replace(ordered(self.providers.clone(), ids, |p| {
            p.input.id.as_deref().unwrap_or_default()
        })?)
    }
    pub fn reorder_keys(&mut self, id: &str, ids: Vec<String>) -> Result<Provider> {
        let mut p = self.provider(id)?.clone();
        p.keys = ordered(p.keys, ids, |k| &k.id)?;
        self.put(p, false)
    }
    fn png(&self, id: &str) -> Result<PathBuf> {
        let safe = uuid::Uuid::parse_str(id).map_err(|_| err("not_found"))?;
        Ok(self.dir.join(format!("{safe}.png")))
    }
    pub fn image(&self, id: &str) -> Result<Vec<u8>> {
        let detail = self.detail(id)?;
        if !detail.item.has_image {
            return Err(err("not_found"));
        }
        fs::read(self.png(id)?).map_err(storage)
    }
    pub fn add(
        &mut self,
        s: &SolveState,
        png: Option<&[u8]>,
        created: &str,
        source: Option<&str>,
        duration_ms: Option<u64>,
    ) -> Result<Option<String>> {
        let a = &s.solution;
        if s.phase != "done" || matches!(a.kind, None | Some(Kind::None)) {
            return Ok(None);
        }
        let id = uuid();
        let path = self.png(&id)?;
        let tx = self.db.unchecked_transaction().map_err(storage)?;
        if let Some(source) = source {
            tx.execute("INSERT INTO imported VALUES (?)", [source])
                .map_err(storage)?;
        }
        let mut search = format!("{}\n{}\n{}", a.title, a.subject, a.explanation);
        for answer in &a.answers {
            search.push_str(&format!(
                "\n{} {} {}",
                answer.label.as_deref().unwrap_or_default(),
                answer.choice.as_deref().unwrap_or_default(),
                answer.text
            ));
        }
        tx.execute(
            "INSERT INTO history VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                id,
                created,
                serde_json::to_string(&a.kind).map_err(storage)?,
                a.title,
                a.subject,
                serde_json::to_string(&a.answers).map_err(storage)?,
                s.model,
                png.is_some(),
                a.explanation,
                s.provider_name,
                fold(&search),
                duration_ms
            ],
        )
        .map_err(storage)?;
        if let Some(bytes) = png {
            fs::write(&path, bytes).map_err(storage)?;
        }
        tx.commit().map_err(storage)?;
        Ok(Some(id))
    }
    pub fn history(
        &self,
        q: &str,
        subject: Option<String>,
        limit: u32,
        offset: u32,
    ) -> Result<Page> {
        let filter = " FROM history WHERE instr(search,?1)>0 AND (?2 IS NULL OR subject=?2)";
        let query = fold(q);
        let total = self
            .db
            .query_row(
                &format!("SELECT count(*){filter}"),
                params![query, subject],
                |r| r.get(0),
            )
            .map_err(storage)?;
        let mut stmt=self.db.prepare(&format!("SELECT id,created,kind,title,subject,answers,model,image,duration{filter} ORDER BY created DESC,rowid DESC LIMIT ?3 OFFSET ?4")).map_err(storage)?;
        let items = stmt
            .query_map(params![query, subject, limit, offset], row_item)
            .map_err(storage)?
            .collect::<rusqlite::Result<_>>()
            .map_err(storage)?;
        Ok(Page { items, total })
    }
    pub fn detail(&self, id: &str) -> Result<Detail> {
        self.db.query_row("SELECT id,created,kind,title,subject,answers,model,image,duration,explanation,provider FROM history WHERE id=?",[id],|r|Ok(Detail{item:row_item(r)?,explanation:r.get(9)?,provider_name:r.get(10)?})).map_err(|e|match e{rusqlite::Error::QueryReturnedNoRows=>err("not_found"),_=>storage(e)})
    }
    pub fn subjects(&self) -> Result<Vec<String>> {
        let mut stmt = self
            .db
            .prepare("SELECT DISTINCT subject FROM history WHERE subject<>'' ORDER BY subject")
            .map_err(storage)?;
        let rows = stmt.query_map([], |r| r.get(0)).map_err(storage)?;
        rows.collect::<rusqlite::Result<_>>().map_err(storage)
    }
    pub fn remove(&mut self, id: Option<&str>) -> Result {
        let tx = self.db.unchecked_transaction().map_err(storage)?;
        let mut paths = Vec::new();
        {
            let mut stmt = tx
                .prepare("SELECT id FROM history WHERE image=1 AND (?1 IS NULL OR id=?1)")
                .map_err(storage)?;
            for row in stmt
                .query_map([id], |r| r.get::<_, String>(0))
                .map_err(storage)?
            {
                paths.push(self.png(&row.map_err(storage)?)?);
            }
        }
        let count = tx
            .execute("DELETE FROM history WHERE ?1 IS NULL OR id=?1", [id])
            .map_err(storage)?;
        if count == 0 && id.is_some() {
            return Err(err("not_found"));
        }
        tx.commit().map_err(storage)?;
        for path in paths {
            if path.exists() {
                fs::remove_file(path).map_err(storage)?;
            }
        }
        Ok(())
    }
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct OldKey {
    key: String,
    description: String,
}
#[derive(Default, Deserialize)]
#[serde(default, rename_all = "PascalCase")]
struct OldItem {
    id: String,
    timestamp: String,
    lecture: String,
    lecture_tr: String,
    lecture_en: String,
    question_title: String,
    answer: String,
    solution_steps: String,
    screenshot_path: String,
    used_model: String,
}
fn read_old<T: Default + DeserializeOwned>(path: &Path) -> Result<T> {
    if !path.try_exists().map_err(storage)? {
        return Ok(T::default());
    }
    let text = fs::read_to_string(path).map_err(storage)?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(storage)
}
impl Store {
    fn seen(&self, source: &str) -> Result<bool> {
        self.db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM imported WHERE source=?)",
                [source],
                |r| r.get(0),
            )
            .map_err(storage)
    }
    pub fn legacy(&mut self, root: &Path, import: bool) -> Result<LegacyStatus> {
        let mut status = LegacyStatus::default();
        let keys: Vec<OldKey> = read_old(&root.join("apikeys.json"))?;
        let history = root.join("History");
        let items: Vec<OldItem> = read_old(&history.join("history.json"))?;
        let settings: serde_json::Value = read_old(&root.join("settings.json"))?;
        if import && !self.dir.join("settings.json").exists() && settings["TurboMode"] == true {
            self.settings(Settings {
                answer_only: true,
                ..self.settings.clone()
            })?;
        }
        for (index, key) in keys.into_iter().enumerate() {
            let source = format!("key-{index}");
            if key.key.is_empty() || self.seen(&source)? {
                continue;
            }
            if import {
                let mut p = self
                    .providers
                    .iter()
                    .find(|p| p.input.id.as_deref() == Some("legacy-gemini"))
                    .cloned()
                    .unwrap_or_else(|| Provider {
                        input: ProviderInput {
                            id: Some("legacy-gemini".into()),
                            kind: Api::Gemini,
                            name: "Gemini".into(),
                            base_url: GEMINI.into(),
                            model: MODEL.into(),
                            enabled: true,
                            key_mode: UseMode::Fixed,
                        },
                        keys: Vec::new(),
                    });
                if !p.keys.iter().any(|k| k.id == source) {
                    let name = if key.description.trim().is_empty() {
                        format!("Gemini {}", index + 1)
                    } else {
                        key.description
                    };
                    self.append_key(&mut p, name, &key.key)?;
                    let k = p.keys.last_mut().unwrap();
                    let generated = std::mem::replace(&mut k.id, source.clone());
                    self.keys.write(&source, &key.key)?;
                    self.keys.write(&generated, "")?;
                    self.put(p, true)?;
                }
                self.db
                    .execute("INSERT INTO imported VALUES(?)", [source])
                    .map_err(storage)?;
            }
            status.keys += 1;
        }
        for item in items {
            let source = format!("history-{}", item.id);
            if self.seen(&source)? {
                continue;
            }
            if import {
                let image = Path::new(&item.screenshot_path)
                    .file_name()
                    .map(|file| history.join("Screenshots").join(file));
                let png = image
                    .filter(|p| p.is_file())
                    .map(fs::read)
                    .transpose()
                    .map_err(storage)?;
                let subject = match self.settings.language {
                    Language::Tr => item.lecture_tr,
                    Language::En => item.lecture_en,
                };
                let solution = Solution {
                    kind: Some(Kind::Open),
                    answers: vec![Answer {
                        label: None,
                        choice: None,
                        text: item.answer,
                    }],
                    title: item.question_title,
                    subject: if subject.is_empty() {
                        item.lecture
                    } else {
                        subject
                    },
                    explanation: item.solution_steps,
                };
                let state = SolveState {
                    id: uuid(),
                    phase: "done",
                    solution,
                    provider_name: "Gemini".into(),
                    model: item.used_model,
                    answer_only: false,
                    error: None,
                    history_id: None,
                };
                let created = chrono::DateTime::parse_from_rfc3339(&item.timestamp)
                    .map(|d| {
                        d.to_utc()
                            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
                    })
                    .unwrap_or(item.timestamp);
                self.add(&state, png.as_deref(), &created, Some(&source), None)?;
            }
            status.solutions += 1;
        }
        // Only what is not here yet counts; the offer ends once everything is imported.
        status.available = status.keys + status.solutions > 0;
        Ok(status)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    #[derive(Default)]
    struct Fake(HashMap<String, String>);
    impl Keys for Fake {
        fn read(&self, id: &str) -> Result<Option<String>> {
            Ok(self.0.get(id).cloned())
        }
        fn write(&mut self, id: &str, value: &str) -> Result {
            self.0.insert(id.into(), value.into());
            Ok(())
        }
    }
    #[test]
    fn corrupt_settings() {
        let tmp = tempfile::tempdir().unwrap();
        fs::write(tmp.path().join("settings.json"), "{broken").unwrap();
        let mut db = Store::open(tmp.path().into(), Box::<Fake>::default()).unwrap();
        db.settings(Settings::default()).unwrap();
        assert!(fs::read_dir(tmp.path())
            .unwrap()
            .flatten()
            .any(|p| fs::read_to_string(p.path()).ok().as_deref() == Some("{broken")));
    }
    #[test]
    fn import_twice_and_search() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path();
        fs::create_dir_all(root.join("History/Screenshots")).unwrap();
        fs::write(
            root.join("apikeys.json"),
            r#"[{"Key":"fake-secret","Description":"School"},{"Key":"another"}]"#,
        )
        .unwrap();
        fs::write(root.join("settings.json"), r#"{"TurboMode":true}"#).unwrap();
        fs::write(root.join("History/Screenshots/sample.png"), b"image").unwrap();
        fs::write(root.join("History/history.json"),r#"[{"Id":"abc","QuestionTitle":"İZMİR","LectureTr":"IŞIK","Answer":"BİLGİ","SolutionSteps":"ISLAK","ScreenshotPath":"C:\\old\\sample.png"}]"#).unwrap();
        let mut db = Store::open(root.join("new"), Box::<Fake>::default()).unwrap();
        assert!(db.legacy(root, false).unwrap().available);
        assert_eq!(db.legacy(root, true).unwrap().keys, 2);
        assert!(!db.legacy(root, false).unwrap().available);
        let second = db.legacy(root, true).unwrap();
        assert_eq!((second.keys, second.solutions), (0, 0));
        assert!(db.settings.answer_only);
        assert_eq!(db.providers.len(), 1);
        assert_eq!(db.providers[0].keys.len(), 2);
        assert!(!fs::read_to_string(db.dir.join("providers.json"))
            .unwrap()
            .contains("fake-secret"));
        for q in ["izmir", "ışık", "bilgi", "ıslak"] {
            let page = db.history(q, None, 10, 0).unwrap();
            assert_eq!(page.total, 1);
            assert_eq!(db.image(&page.items[0].id).unwrap(), b"image");
        }
    }

    #[test]
    fn older_history_gets_a_duration() {
        let tmp = tempfile::tempdir().unwrap();
        let state = |title: &str| SolveState {
            id: String::new(),
            phase: "done",
            solution: Solution {
                kind: Some(Kind::Open),
                title: title.into(),
                explanation: "E".into(),
                ..Solution::default()
            },
            provider_name: "P".into(),
            model: "M".into(),
            answer_only: false,
            error: None,
            history_id: None,
        };
        let open = || Store::open(tmp.path().into(), Box::<Fake>::default()).unwrap();
        let mut db = open();
        db.add(&state("old"), None, "2026-01-01", None, None)
            .unwrap();
        db.db
            .execute_batch("ALTER TABLE history DROP COLUMN duration")
            .unwrap();
        drop(db);
        let mut db = open();
        let id = db
            .add(&state("new"), None, "2026-01-02", None, Some(5800))
            .unwrap()
            .unwrap();
        let items = db.history("", None, 10, 0).unwrap().items;
        assert_eq!(
            items
                .iter()
                .map(|i| (i.title.as_str(), i.duration_ms))
                .collect::<Vec<_>>(),
            [("new", Some(5800)), ("old", None)]
        );
        let detail = db.detail(&id).unwrap();
        assert_eq!(
            (detail.explanation.as_str(), detail.provider_name.as_str()),
            ("E", "P")
        );
    }

    #[test]
    fn delete_key_removes_credential() {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path().into(), Box::<Fake>::default()).unwrap();
        let p = db
            .save(
                ProviderInput {
                    id: None,
                    kind: Api::Gemini,
                    name: "Gemini".into(),
                    base_url: GEMINI.into(),
                    model: MODEL.into(),
                    enabled: true,
                    key_mode: UseMode::Fixed,
                },
                Some("super-secret-value".into()),
            )
            .unwrap();
        let pid = p.input.id.clone().unwrap();
        let kid = p.keys[0].id.clone();
        assert_eq!(db.secret(&kid).unwrap(), "super-secret-value");

        let updated = db.delete_key(&pid, &kid).unwrap();
        assert!(updated.keys.is_empty());
        assert_eq!(db.keys.read(&kid).unwrap().as_deref(), Some(""));
    }
}
