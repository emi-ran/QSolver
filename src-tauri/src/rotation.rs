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
        if let Some(index) = items
            .iter()
            .position(|item| Some(id(item)) == last.map(String::as_str))
        {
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
        let mut unreadable = None;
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
                // One lost credential must not stop the other keys.
                let key = match db.secret(&k.id) {
                    Ok(key) => key,
                    Err(e) => {
                        unreadable = Some(e);
                        continue;
                    }
                };
                let target = Endpoint {
                    input: p.input.clone(),
                    key,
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
        match unreadable {
            Some(e) if ready.is_empty() => Err(e),
            _ => Ok(ready),
        }
    }
    pub fn next_retry_at(&self) -> Option<DateTime<Utc>> {
        let now = Utc::now();
        self.errors
            .values()
            .filter_map(|v| *v)
            .filter(|until| *until > now)
            .min()
    }
    pub fn record(&mut self, p: &Endpoint, error: Option<&AppError>, test: bool) -> bool {
        let Some(id) = &p.input.id else {
            return false;
        };
        if error.is_none() && !test {
            self.last = Some(id.clone());
            if let Some(key) = &p.key_id {
                self.keys.insert(id.clone(), key.clone());
            }
        }
        let Some(key) = &p.key_id else {
            return false;
        };
        match error {
            None if test || !matches!(self.errors.get(key), Some(None)) => {
                self.errors.remove(key).is_some()
            }
            Some(e) if e.code == "auth" => {
                let changed = !matches!(self.errors.get(key), Some(None));
                self.errors.insert(key.clone(), None);
                changed
            }
            Some(e) if e.code == "rate_limit" && !matches!(self.errors.get(key), Some(None)) => {
                let until = e
                    .retry
                    .unwrap_or_else(|| Utc::now() + TimeDelta::seconds(60));
                self.errors.insert(key.clone(), Some(until));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Keys;

    #[derive(Default)]
    struct FakeKeys(HashMap<String, String>);
    impl Keys for FakeKeys {
        fn read(&self, id: &str) -> Result<Option<String>> {
            Ok(self.0.get(id).cloned())
        }
        fn write(&mut self, id: &str, value: &str) -> Result {
            if value.is_empty() {
                self.0.remove(id);
            } else {
                self.0.insert(id.into(), value.into());
            }
            Ok(())
        }
    }

    fn make_store(
        provider_mode: UseMode,
        key_mode: UseMode,
    ) -> (tempfile::TempDir, Store, String, String) {
        let tmp = tempfile::tempdir().unwrap();
        let mut db = Store::open(tmp.path().into(), Box::<FakeKeys>::default()).unwrap();
        db.settings(Settings {
            provider_mode,
            ..Settings::default()
        })
        .unwrap();

        let p1 = db
            .save(
                ProviderInput {
                    id: None,
                    kind: Api::Gemini,
                    name: "P1".into(),
                    base_url: GEMINI.into(),
                    model: MODEL.into(),
                    enabled: true,
                    key_mode,
                },
                None,
            )
            .unwrap();
        let p1_id = p1.input.id.clone().unwrap();
        db.add_key(&p1_id, "k1".into(), "secret-key-1111").unwrap();
        db.add_key(&p1_id, "k2".into(), "secret-key-2222").unwrap();
        let p1 = db.add_key(&p1_id, "k3".into(), "secret-key-3333").unwrap();
        db.update_key(&p1_id, &p1.keys[2].id, "k3-off".into(), false)
            .unwrap();

        let p2 = db
            .save(
                ProviderInput {
                    id: None,
                    kind: Api::Gemini,
                    name: "P2".into(),
                    base_url: GEMINI.into(),
                    model: MODEL.into(),
                    enabled: true,
                    key_mode: UseMode::Fixed,
                },
                None,
            )
            .unwrap();
        let p2_id = p2.input.id.clone().unwrap();
        db.add_key(&p2_id, "p2k1".into(), "secret-key-4444")
            .unwrap();

        db.save(
            ProviderInput {
                id: None,
                kind: Api::Gemini,
                name: "P3".into(),
                base_url: GEMINI.into(),
                model: MODEL.into(),
                enabled: false,
                key_mode: UseMode::Fixed,
            },
            Some("secret-key-5555".into()),
        )
        .unwrap();
        (tmp, db, p1_id, p2_id)
    }

    fn ids(plan: &[Endpoint]) -> Vec<(String, String)> {
        plan.iter()
            .map(|e| (e.input.id.clone().unwrap(), e.key.clone()))
            .collect()
    }

    #[test]
    fn fixed_and_rotate_providers_and_keys() {
        let (_tmp1, db_fixed, p1_id, p2_id) = make_store(UseMode::Fixed, UseMode::Fixed);
        let mut rot = Rotation::default();
        let plan = rot.plan(&db_fixed).unwrap();
        assert_eq!(
            ids(&plan),
            vec![
                (p1_id.clone(), "secret-key-1111".into()),
                (p1_id.clone(), "secret-key-2222".into()),
                (p2_id.clone(), "secret-key-4444".into()),
            ]
        );
        // Successful call on p1/k1 does not rotate in fixed mode.
        rot.record(&plan[0], None, false);
        assert_eq!(ids(&rot.plan(&db_fixed).unwrap()), ids(&plan));

        let (_tmp2, db_rot, p1_id, p2_id) = make_store(UseMode::Rotate, UseMode::Rotate);
        let mut rot = Rotation::default();
        let plan1 = rot.plan(&db_rot).unwrap();
        assert_eq!(plan1[0].input.id.as_deref(), Some(p1_id.as_str()));
        assert_eq!(plan1[0].key, "secret-key-1111");
        rot.record(&plan1[0], None, false);

        let plan2 = rot.plan(&db_rot).unwrap();
        // Provider rotates to p2 first, then p1 starts with k2.
        assert_eq!(
            ids(&plan2),
            vec![
                (p2_id, "secret-key-4444".into()),
                (p1_id.clone(), "secret-key-2222".into()),
                (p1_id, "secret-key-1111".into()),
            ]
        );
    }

    #[test]
    fn unreadable_key_is_skipped() {
        let (_tmp, mut db, p1_id, p2_id) = make_store(UseMode::Fixed, UseMode::Fixed);
        let keys: Vec<_> = db
            .providers
            .iter()
            .flat_map(|p| p.keys.iter().map(|k| k.id.clone()))
            .collect();
        db.keys.write(&keys[0], "").unwrap();
        assert_eq!(
            ids(&Rotation::default().plan(&db).unwrap()),
            vec![
                (p1_id, "secret-key-2222".into()),
                (p2_id, "secret-key-4444".into())
            ]
        );
        for id in &keys {
            db.keys.write(id, "").unwrap();
        }
        assert_eq!(
            Rotation::default().plan(&db).err().map(|e| e.code),
            Some("auth")
        );
    }

    #[test]
    fn limited_and_invalid_keys_last_and_recover() {
        let (_tmp, db, p1_id, p2_id) = make_store(UseMode::Fixed, UseMode::Fixed);
        let mut rot = Rotation::default();
        let initial = rot.plan(&db).unwrap();
        let k1 = &initial[0];
        let k2 = &initial[1];

        let mut rl = err("rate_limit");
        let until = Utc::now() + TimeDelta::seconds(30);
        rl.retry = Some(until);
        assert!(rot.record(k1, Some(&rl), false));
        assert!(rot.record(k2, Some(&err("auth")), false));
        assert!(!rot.record(k2, Some(&err("auth")), false));
        assert_eq!(rot.next_retry_at(), Some(until));

        let after_errors = rot.plan(&db).unwrap();
        // p2 is ready, so it comes first; limited k1 and invalid k2 are pushed to the end.
        assert_eq!(
            ids(&after_errors),
            vec![
                (p2_id, "secret-key-4444".into()),
                (p1_id.clone(), "secret-key-1111".into()),
                (p1_id, "secret-key-2222".into()),
            ]
        );
        let snap = rot.snapshot(&db);
        assert_eq!(snap[0].keys[0].status, KeyStatus::Limited);
        assert_eq!(snap[0].keys[1].status, KeyStatus::Invalid);

        // Normal solve success does NOT recover an invalid key.
        assert!(!rot.record(k2, None, false));
        assert_eq!(rot.snapshot(&db)[0].keys[1].status, KeyStatus::Invalid);

        // Successful test DOES recover an invalid key.
        assert!(rot.record(k2, None, true));
        assert_eq!(rot.snapshot(&db)[0].keys[1].status, KeyStatus::Ready);

        // Normal solve success recovers a limited key.
        assert!(rot.record(k1, None, false));
        assert_eq!(rot.snapshot(&db)[0].keys[0].status, KeyStatus::Ready);
        assert_eq!(rot.next_retry_at(), None);
    }
}
