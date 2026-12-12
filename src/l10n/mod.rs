use std::collections::HashMap;

use crate::model::Language;

#[derive(Clone)]
pub struct Strings {
    map: HashMap<String, String>,
}

impl Strings {
    pub fn load(language: Language) -> Self {
        let raw = match language {
            Language::Vi => include_str!("vi.json"),
            Language::Zh => include_str!("zh-CN.json"),
            Language::En => include_str!("en.json"),
        };
        let map = serde_json::from_str(raw).unwrap_or_default();
        Self { map }
    }

    pub fn get(&self, key: &str) -> String {
        self.map
            .get(key)
            .cloned()
            .unwrap_or_else(|| key.to_string())
    }

    pub fn entries(&self) -> &HashMap<String, String> {
        &self.map
    }

    pub fn fmt(&self, key: &str, args: &[&str]) -> String {
        let mut text = self.get(key);
        for (index, arg) in args.iter().enumerate().rev() {
            text = text.replace(&format!("{{{index}}}"), arg);
        }
        text
    }
}

pub fn commit_message(
    strings: &Strings,
    kind: crate::model::CommitKind,
    summary: &str,
    part: &str,
    changed: &str,
    reason: &str,
) -> String {
    let summary = summary.trim();
    let mut lines = vec![format!("[{}] {summary}", strings.get(kind.label_key()))];
    let mut extra = Vec::new();
    push_extra(&mut extra, &strings.get("msg.part"), part);
    push_extra(&mut extra, &strings.get("msg.changed"), changed);
    push_extra(&mut extra, &strings.get("msg.reason"), reason);
    if !extra.is_empty() {
        lines.push(String::new());
        lines.extend(extra);
    }
    lines.join("\n")
}

fn push_extra(out: &mut Vec<String>, label: &str, value: &str) {
    let value = value.trim();
    if !value.is_empty() {
        out.push(format!("{label}: {value}"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::CommitKind;

    fn keys(raw: &str) -> Vec<String> {
        let map: HashMap<String, String> = serde_json::from_str(raw).unwrap();
        let mut keys: Vec<_> = map.keys().cloned().collect();
        keys.sort();
        keys
    }

    #[test]
    fn locales_have_the_same_keys() {
        let vi = keys(include_str!("vi.json"));
        let en = keys(include_str!("en.json"));
        let zh = keys(include_str!("zh-CN.json"));
        assert_eq!(vi, en);
        assert_eq!(vi, zh);
    }

    #[test]
    fn commit_message_skips_empty_fields() {
        let vi = Strings::load(Language::Vi);
        let only = commit_message(&vi, CommitKind::Fix, "Sửa nút lưu đơn hàng", "", "  ", "");
        assert_eq!(only, "[Sửa lỗi] Sửa nút lưu đơn hàng");
        let full = commit_message(
            &vi,
            CommitKind::Fix,
            "Sửa nút lưu đơn hàng",
            "Màn hình đơn hàng",
            "Nút lưu không ghi đơn khi thiếu số lượng",
            "Người dùng bấm lưu nhưng dữ liệu không vào kho",
        );
        assert_eq!(
            full,
            "[Sửa lỗi] Sửa nút lưu đơn hàng\n\nPhần: Màn hình đơn hàng\nĐã sửa: Nút lưu không ghi đơn khi thiếu số lượng\nLý do: Người dùng bấm lưu nhưng dữ liệu không vào kho"
        );
        let zh = Strings::load(Language::Zh);
        assert_eq!(zh.get("msg.initial"), "初始版本");
        let en = Strings::load(Language::En);
        assert_eq!(en.get("form.type.feature"), "Add feature");
    }
}
