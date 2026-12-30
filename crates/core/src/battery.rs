//! Battery Hub: the battery levels of wireless mice, keyboards, headsets and controllers,
//! as Battery Hub reports them over its local state pipe.
use serde::Deserialize;

/// One device in Battery Hub's snapshot.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Device {
    pub id: String,
    pub name: String,
    /// 0–100, or unknown.
    pub level: Option<u8>,
    pub charging: bool,
    pub online: bool,
    /// `mouse`, `keyboard`, `headset`, `gamepad`.
    pub kind: String,
    pub source: String,
    /// `wired`, `wireless24`, `bluetooth`, `none`.
    pub connection: String,
    pub approx: String,
    /// Unix time in milliseconds.
    pub updated_at: i64,
    /// Alert threshold; -1 disables it.
    pub low_battery: i32,
    /// Active onboard configuration/profile name; empty when the device has none.
    pub config: String,
}

impl Device {
    /// A level that is worth showing: the device is online and gave a reading.
    pub fn reading(&self) -> Option<u8> {
        self.online.then_some(self.level).flatten()
    }
    /// At or below its low-battery threshold, while not charging.
    pub fn low(&self) -> bool {
        self.low_battery >= 0 && !self.charging && self.reading().is_some_and(|l| l as i32 <= self.low_battery)
    }
}

/// What Battery Hub knows at the moment it is asked.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Snapshot {
    pub version: u32,
    /// Unix time in milliseconds.
    pub generated_at: i64,
    pub devices: Vec<Device>,
}

impl Snapshot {
    /// The devices not hidden, the most urgent first: online with a level by level, then those
    /// without a reading, then offline ones; by name inside each group.
    pub fn ordered<'a>(&'a self, hidden: &'a [String]) -> Vec<&'a Device> {
        let mut v: Vec<&Device> = self.devices.iter().filter(|d| !hidden.iter().any(|h| h == &d.id)).collect();
        v.sort_by(|a, b| rank(a).cmp(&rank(b)).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase())));
        v
    }
    /// The online device with the lowest level, if any is not hidden.
    pub fn lowest<'a>(&'a self, hidden: &'a [String]) -> Option<&'a Device> {
        self.devices
            .iter()
            .filter(|d| !hidden.iter().any(|h| h == &d.id))
            .filter_map(|d| Some((d.reading()?, d)))
            .min_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.charging.cmp(&b.1.charging)))
            .map(|(_, d)| d)
    }
}

fn rank(d: &Device) -> (u8, u8) {
    match (d.online, d.level) {
        (true, Some(l)) => (0, l),
        (true, None) => (1, 0),
        (false, _) => (2, 0),
    }
}

/// Reads what Battery Hub sent on its pipe. Anything else is no answer at all.
pub fn parse(text: &str) -> Option<Snapshot> {
    let mut s: Snapshot = serde_json::from_str(text).ok()?;
    if s.version != 1 {
        return None;
    }
    s.devices.retain(|d| !d.id.is_empty());
    for d in &mut s.devices {
        d.level = d.level.map(|l| l.min(100));
        if d.name.trim().is_empty() {
            d.name = d.id.clone();
        }
        d.config = d.config.trim().to_string();
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reads_a_snapshot() {
        let s = parse(
            r#"{"version":1,"generatedAt":1000,"devices":[
                {"id":"logitech:0AC4:FF","name":"G535","level":150,"charging":true,"online":true,"kind":"headset","source":"logitech","connection":"wireless24","updatedAt":900,"lowBattery":50,"config":""},
                {"id":"rapoo:1","name":"","level":20,"charging":false,"online":true,"kind":"mouse","source":"rapoo","connection":"wireless24","lowBattery":30,"config":" 办公模式 "},
                {"id":"tsg:2","name":"Mouse","level":80,"charging":false,"online":false,"lowBattery":20}
            ]}"#,
        )
        .unwrap();
        assert_eq!(s.devices.len(), 3);
        assert_eq!(s.devices[0].level, Some(100));
        assert_eq!(s.devices[1].name, "rapoo:1");
        assert!(!s.devices[0].low());
        assert!(s.devices[1].low());
        assert!(!s.devices[2].low());
        assert_eq!(s.devices[2].reading(), None);
        assert_eq!(s.devices[0].config, "");
        assert_eq!(s.devices[1].config, "办公模式");
        assert_eq!(s.devices[2].config, "");
    }
    #[test]
    fn config_is_trimmed_and_missing_config_is_empty() {
        let s = parse(r#"{"version":1,"devices":[{"id":"a","config":"   "},{"id":"b"}]}"#).unwrap();
        assert_eq!(s.devices[0].config, "");
        assert_eq!(s.devices[1].config, "");
    }
    #[test]
    fn no_answer_is_none() {
        assert!(parse("").is_none());
        assert!(parse("not json").is_none());
        assert!(parse(r#"{"version":2,"devices":[]}"#).is_none());
        let empty = parse(r#"{"version":1,"generatedAt":0,"devices":[]}"#).unwrap();
        assert!(empty.devices.is_empty());
    }
    #[test]
    fn lowest_and_order_skip_hidden_and_offline() {
        let dev = |id: &str, level, charging, online, low| Device { id: id.into(), name: id.into(), level, charging, online, low_battery: low, ..Default::default() };
        let s = Snapshot {
            version: 1,
            generated_at: 0,
            devices: vec![dev("a", Some(40), false, true, 20), dev("b", Some(15), true, true, 20), dev("c", Some(10), false, false, 20), dev("d", None, false, true, 20)],
        };
        assert_eq!(s.lowest(&[]).unwrap().id, "b");
        assert_eq!(s.lowest(&["b".into()]).unwrap().id, "a");
        assert_eq!(s.ordered(&[]).iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), ["b", "a", "d", "c"]);
        assert_eq!(s.ordered(&["a".into()]).len(), 3);
    }
    #[test]
    fn charging_is_not_low() {
        let d = Device { level: Some(10), charging: true, online: true, low_battery: 20, ..Default::default() };
        assert!(!d.low());
        assert!(!Device { charging: false, low_battery: -1, ..d.clone() }.low());
    }
}
