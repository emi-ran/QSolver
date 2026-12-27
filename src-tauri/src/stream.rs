use crate::types::*;
use serde_json::Value;

pub fn bad() -> AppError {
    err("bad_response")
}

// Decode only complete top-level values. A partial string can be displayed up to
// the last valid escape, but an array must be closed before it becomes visible.
pub fn partial(text: &str) -> Solution {
    let mut out = Solution::default();
    let Some((_, mut rest)) = text.split_once('{') else {
        return out;
    };
    loop {
        rest = rest.trim_start();
        let mut keys = serde_json::Deserializer::from_str(rest).into_iter::<String>();
        let Some(Ok(key)) = keys.next() else { break };
        let Some(value) = rest[keys.byte_offset()..].trim_start().strip_prefix(':') else {
            break;
        };
        let value = value.trim_start();
        let mut values = serde_json::Deserializer::from_str(value).into_iter::<Value>();
        let Some(Ok(v)) = values.next() else {
            if key == "explanation" && value.starts_with('"') {
                let mut string = value.to_owned();
                // Allow a split within \uXXXX, a surrogate pair or a backslash.
                for _ in 0..=12 {
                    if string.is_empty() {
                        break;
                    }
                    string.push('"');
                    if let Ok(decoded) = serde_json::from_str(&string) {
                        out.explanation = decoded;
                        break;
                    }
                    string.pop();
                    string.pop();
                }
            }
            break;
        };
        match key.as_str() {
            "kind" => out.kind = serde_json::from_value(v).ok(),
            "answers" => out.answers = serde_json::from_value(v).unwrap_or_default(),
            "title" => out.title = v.as_str().unwrap_or_default().into(),
            "subject" => out.subject = v.as_str().unwrap_or_default().into(),
            "explanation" => out.explanation = v.as_str().unwrap_or_default().into(),
            _ => {}
        }
        let Some(next) = value[values.byte_offset()..].trim_start().strip_prefix(',') else {
            break;
        };
        rest = next;
    }
    out
}

pub fn finish(text: &str, short: bool) -> Result<Solution> {
    let start = text.find('{').ok_or_else(bad)?;
    let value = serde_json::Deserializer::from_str(&text[start..])
        .into_iter::<Value>()
        .next()
        .ok_or_else(bad)?
        .map_err(|_| bad())?;
    if !short && !value["explanation"].is_string() {
        return Err(bad());
    }
    let mut result: Solution = serde_json::from_value(value).map_err(|_| bad())?;
    let kind = result.kind.as_ref().ok_or_else(bad)?;
    if *kind == Kind::None {
        result.answers.clear()
    } else if result.answers.is_empty()
        || result.answers.iter().any(|a| {
            a.text.trim().is_empty() && a.choice.as_deref().is_none_or(|c| c.trim().is_empty())
        })
    {
        return Err(bad());
    }
    if short {
        result.explanation.clear()
    }
    Ok(result)
}

#[derive(Default)]
pub struct Sse {
    line: Vec<u8>,
    event: String,
    data: String,
    pub text: String,
    pub done: bool,
}
impl Sse {
    pub fn push(&mut self, api: Api, bytes: &[u8]) -> Result {
        for &byte in bytes {
            if self.done {
                break;
            }
            if byte != b'\n' {
                self.line.push(byte);
                continue;
            }
            let line = std::str::from_utf8(&self.line)
                .map_err(|_| bad())?
                .trim_end_matches('\r');
            if line.is_empty() {
                if !self.data.is_empty() {
                    self.dispatch(api)?;
                }
                self.event.clear();
                self.data.clear();
            } else if let Some(event) = line.strip_prefix("event:") {
                self.event = event.trim().into()
            } else if let Some(data) = line.strip_prefix("data:") {
                if !self.data.is_empty() {
                    self.data.push('\n')
                }
                self.data.push_str(data.trim_start());
            }
            self.line.clear();
        }
        Ok(())
    }
    fn dispatch(&mut self, api: Api) -> Result {
        if self.data.trim() == "[DONE]" {
            self.done = true;
            return Ok(());
        }
        let v: Value = serde_json::from_str(&self.data).map_err(|_| bad())?;
        let event = v["event_type"].as_str().unwrap_or(&self.event);
        if !v["error"].is_null() || matches!(event, "error" | "interaction.failed") {
            return Err(crate::api::classify(
                v["error"]["code"].as_u64().unwrap_or(400) as u16,
                &self.data,
            ));
        }
        match api {
            Api::Gemini => match event {
                "step.delta" if v["delta"]["type"] == "text" => self
                    .text
                    .push_str(v["delta"]["text"].as_str().ok_or_else(bad)?),
                "interaction.completed" => {
                    if v["interaction"]["status"] != "completed" {
                        return Err(bad());
                    }
                    self.done = true;
                }
                _ => {}
            },
            Api::Openai => {
                let choice = &v["choices"][0];
                if let Some(delta) = choice["delta"]["content"].as_str() {
                    self.text.push_str(delta)
                }
                if let Some(reason) = choice["finish_reason"].as_str() {
                    if matches!(reason, "length" | "content_filter") {
                        return Err(bad());
                    }
                    self.done = true;
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_split() {
        let answers = r#"[{"text":"İçerik ] } \" \\","choice":null,"label":"1"}]"#;
        for body in [
            format!(
                r#"{{"answers":{answers},"title":"t","kind":"open","subject":"s","explanation":"A\nB\u0123"}}"#
            ),
            format!(
                r#"{{"explanation":"A\nB\u0123","subject":"s","title":"t","kind":"open","answers":{answers}}}"#
            ),
        ] {
            let text = format!("Preface\n```json\n{body}\n```");
            let end = text.find(answers).unwrap() + answers.len();
            for (split, _) in text.char_indices() {
                let p = partial(&text[..split]);
                assert_eq!(p.answers.len(), usize::from(split >= end));
                let mut combined = text[..split].to_string();
                combined.push_str(&text[split..]);
                assert_eq!(finish(&combined, false).unwrap().explanation, "A\nBģ");
            }
        }
    }
    #[test]
    fn both_protocols() {
        let gemini="event: step.delta\r\ndata: {\"delta\":{\"type\":\"thought\",\"text\":\"secret\"}}\r\n\r\ndata: {\"event_type\":\"step.delta\",\"delta\":{\"type\":\"text\",\"text\":\"İ\"}}\n\nevent: interaction.completed\ndata: {\"interaction\":{\"status\":\"completed\"}}\n\n";
        let open="data: {\"choices\":[{\"delta\":{\"reasoning\":\"ignore\",\"content\":\"İ\"}}]}\n\ndata: [DONE]\n\n";
        for (api, stream) in [(Api::Gemini, gemini), (Api::Openai, open)] {
            let mut s = Sse::default();
            for b in stream.as_bytes() {
                s.push(api, &[*b]).unwrap();
            }
            assert!(s.done);
            assert_eq!(s.text, "İ");
        }
        assert!(Sse::default()
            .push(
                Api::Gemini,
                gemini.replace("completed\"}", "incomplete\"}").as_bytes()
            )
            .is_err());
        assert_eq!(
            Sse::default()
                .push(Api::Openai, b"data: {\"error\":{\"code\":429}}\n\n")
                .unwrap_err()
                .code,
            "rate_limit"
        );
    }

    #[test]
    fn choice_without_text_is_an_answer() {
        let json = |choice: &str| {
            format!(
                r#"{{"kind":"choice","answers":[{{"label":null,"choice":{choice},"text":""}}],"title":"T","subject":"S","explanation":"E"}}"#
            )
        };
        assert_eq!(
            finish(&json(r#""C""#), false).unwrap().answers[0]
                .choice
                .as_deref(),
            Some("C")
        );
        assert!(finish(&json("null"), false).is_err());
    }

    #[test]
    fn openai_finish_reasons() {
        let mut s = Sse::default();
        s.push(
            Api::Openai,
            b"data: {\"choices\":[{\"delta\":{\"content\":\"ok\"},\"finish_reason\":\"end_turn\"}]}\n\n",
        )
        .unwrap();
        assert!(s.done);
        assert_eq!(s.text, "ok");

        for reason in ["length", "content_filter"] {
            let chunk = format!(
                "data: {{\"choices\":[{{\"delta\":{{\"content\":\"partial\"}},\"finish_reason\":\"{reason}\"}}]}}\n\n"
            );
            assert_eq!(
                Sse::default()
                    .push(Api::Openai, chunk.as_bytes())
                    .unwrap_err()
                    .code,
                "bad_response"
            );
        }
    }
}
