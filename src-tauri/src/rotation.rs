use crate::{api::Endpoint, store::Store, types::*};
use chrono::{DateTime, TimeDelta, Utc};
use std::collections::HashMap;

#[derive(Default)]
pub struct Rotation {
    last: Option<String>,
    keys: HashMap<String, String>,
    errors: HashMap<String, Option<DateTime<Utc>>>,
}
fn rotate<T>(items: &mut [T], mode: UseMode, last: Option<&String>, id: impl Fn(&T) -> &str) {
    if mode == UseMode::Rotate {
        if let Some(index) = items.iter().position(|item| Some(id(item)) == last.map(String::as_str)) {
            items.rotate_left(index + 1);
        }
    }
}
impl Rotation {
    pub fn snapshot(&self, db: &Store) -> Vec<Provider> {
        let mut list = db.providers.clone();
        for p in &mut list {
            for k in &mut p.keys {
                match self.errors.get(&k.id) {
                    Some(None) => k.status = KeyStatus::Invalid,
                    Some(Some(until)) if until > &Utc::now() => {
                        k.status = KeyStatus::Limited;
                        k.retry_at = Some(until.to_rfc3339());
                    }
                    _ => {}
                }
            }
        }
        list
    }
    pub fn plan(&self, db: &Store) -> Result<Vec<Endpoint>> {
        let mut providers = self.snapshot(db);
        rotate(
            &mut providers,
            db.settings.provider_mode,
            self.last.as_ref(),
            |p| p.input.id.as_deref().unwrap_or_default(),
        );
        let mut ready = Vec::new();
        let mut reserve = Vec::new();
        for mut p in providers.into_iter().filter(|p| p.input.enabled) {
            let id = p.input.id()?;
            if p.keys.is_empty() && p.input.kind == Api::Openai {
                ready.push(Endpoint {
                    input: p.input,
                    key: String::new(),
                    key_id: None,
                });
                continue;
            }
            rotate(&mut p.keys, p.input.key_mode, self.keys.get(id), |k| &k.id);
            for k in p.keys.into_iter().filter(|k| k.enabled) {
                let target = Endpoint {
                    input: p.input.clone(),
                    key: db.secret(&k.id)?,
                    key_id: Some(k.id),
                };
                if k.status == KeyStatus::Ready {
                    ready.push(target)
                } else {
                    reserve.push(target)
                }
            }
        }
        ready.extend(reserve);
        Ok(ready)
    }
    pub fn record(&mut self, p: &Endpoint, error: Option<&AppError>, test: bool) {
        let Some(id) = &p.input.id else { return };
        if error.is_none() && !test {
            self.last = Some(id.clone());
            if let Some(key) = &p.key_id {
                self.keys.insert(id.clone(), key.clone());
            }
        }
        let Some(key) = &p.key_id else { return };
        match error {
            None if test || !matches!(self.errors.get(key), Some(None)) => {
                self.errors.remove(key);
            }
            Some(e) if e.code == "auth" => {
                self.errors.insert(key.clone(), None);
            }
            Some(e) if e.code == "rate_limit" && !matches!(self.errors.get(key), Some(None)) => {
                self.errors.insert(
                    key.clone(),
                    Some(
                        e.retry
                            .unwrap_or_else(|| Utc::now() + TimeDelta::seconds(60)),
                    ),
                );
            }
            _ => {}
        }
    }
}
