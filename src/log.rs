use std::io::Write;
use std::sync::RwLock;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

type SinkFn = Box<dyn Fn(&str) + Send + Sync>;
static SINK: RwLock<Option<SinkFn>> = RwLock::new(None);

pub fn rfc3339(time: SystemTime) -> String {
    let duration = time.duration_since(UNIX_EPOCH).unwrap_or(Duration::ZERO);
    let total_secs = duration.as_secs();
    let millis = duration.subsec_millis();

    let days = (total_secs / 86400) as i64;
    let day_secs = (total_secs % 86400) as u32;

    let hour = day_secs / 3600;
    let minute = (day_secs % 3600) / 60;
    let second = day_secs % 60;

    // Howard Hinnant's civil-from-days algorithm
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u32;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };

    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}.{millis:03}Z")
}

pub fn format_line(time: SystemTime, event: &str, fields: &[(&str, serde_json::Value)]) -> String {
    let mut buf = String::with_capacity(128);
    buf.push('{');

    if let Ok(key_json) = serde_json::to_string("time") {
        buf.push_str(&key_json);
    }
    buf.push(':');
    if let Ok(val_json) = serde_json::to_string(&rfc3339(time)) {
        buf.push_str(&val_json);
    }
    buf.push(',');
    if let Ok(key_json) = serde_json::to_string("event") {
        buf.push_str(&key_json);
    }
    buf.push(':');
    if let Ok(val_json) = serde_json::to_string(event) {
        buf.push_str(&val_json);
    }

    for (k, v) in fields {
        buf.push(',');
        if let Ok(key_json) = serde_json::to_string(k) {
            buf.push_str(&key_json);
        }
        buf.push(':');
        if let Ok(val_json) = serde_json::to_string(v) {
            buf.push_str(&val_json);
        }
    }
    buf.push('}');
    buf
}

pub fn set_sink(sink: Box<dyn Fn(&str) + Send + Sync>) {
    let mut guard = SINK.write().unwrap_or_else(|e| e.into_inner());
    *guard = Some(sink);
}

pub fn clear_sink() {
    let mut guard = SINK.write().unwrap_or_else(|e| e.into_inner());
    *guard = None;
}

pub fn emit(event: &str, fields: &[(&str, serde_json::Value)]) {
    let line = format_line(SystemTime::now(), event, fields);
    let guard = SINK.read().unwrap_or_else(|e| e.into_inner());
    if let Some(ref sink) = *guard {
        sink(&line);
    } else {
        drop(guard);
        let mut out = std::io::stdout().lock();
        let mut bytes = line.into_bytes();
        bytes.push(b'\n');
        let _ = out.write_all(&bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn test_rfc3339_epoch() {
        assert_eq!(rfc3339(UNIX_EPOCH), "1970-01-01T00:00:00.000Z");
    }

    #[test]
    fn test_rfc3339_leap_year_2000() {
        let t = UNIX_EPOCH + Duration::from_secs(951_782_400);
        assert_eq!(rfc3339(t), "2000-02-29T00:00:00.000Z");
    }

    #[test]
    fn test_rfc3339_leap_year_2024_with_millis() {
        let t = UNIX_EPOCH + Duration::from_secs(1_709_164_800) + Duration::from_millis(123);
        assert_eq!(rfc3339(t), "2024-02-29T00:00:00.123Z");
    }

    #[test]
    fn test_rfc3339_known_date() {
        // 1795999999 s = 2026-11-30T00:53:19.000Z
        let t = UNIX_EPOCH + Duration::from_secs(1_795_999_999);
        assert_eq!(rfc3339(t), "2026-11-30T00:53:19.000Z");
    }

    #[test]
    fn test_format_line_order_and_escaping() {
        let fields = [
            (
                "str_key",
                serde_json::Value::String("hello \"world\"\n\\test".to_string()),
            ),
            ("num", serde_json::json!(42)),
            ("nested", serde_json::json!({"a": [1, true, null]})),
        ];

        let line = format_line(UNIX_EPOCH, "test_event", &fields);
        let parsed: serde_json::Value =
            serde_json::from_str(&line).expect("must parse as valid JSON");

        // Verify raw key ordering in serialized line
        let expected_prefixes = [
            "\"time\":",
            "\"event\":",
            "\"str_key\":",
            "\"num\":",
            "\"nested\":",
        ];
        let mut last_idx = 0;
        for prefix in expected_prefixes {
            let idx = line[last_idx..]
                .find(prefix)
                .expect("expected key prefix in order");
            last_idx += idx + prefix.len();
        }

        // Check values preserved
        assert_eq!(parsed["time"], "1970-01-01T00:00:00.000Z");
        assert_eq!(parsed["event"], "test_event");
        assert_eq!(parsed["str_key"], "hello \"world\"\n\\test");
        assert_eq!(parsed["num"], 42);
        assert_eq!(parsed["nested"]["a"][0], 1);
        assert_eq!(parsed["nested"]["a"][1], true);
        assert_eq!(parsed["nested"]["a"][2], serde_json::Value::Null);
    }

    #[test]
    fn test_sink() {
        let captured = Arc::new(Mutex::new(Vec::new()));
        let sink_captured = Arc::clone(&captured);

        set_sink(Box::new(move |line| {
            sink_captured
                .lock()
                .expect("lock captured")
                .push(line.to_string());
        }));

        emit("sink_test_event", &[("ok", serde_json::json!(true))]);

        let lines = captured.lock().expect("lock captured").clone();
        clear_sink();

        assert_eq!(lines.len(), 1);
        assert!(lines[0].contains("sink_test_event"));
        assert!(lines[0].contains("\"ok\":true"));
    }
}
