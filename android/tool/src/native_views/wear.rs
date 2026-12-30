//! Background Wear OS events for the path that the app declares.
use super::{libraries::Libraries, write, Result};
use crate::verify::quoted;
use exact_module_schema::android::Component;
use std::path::Path;

pub(super) const LIBRARY: &str = "com.google.android.gms:play-services-wearable";
pub(super) const BASE: &str = "dev.exact.wear.WearDataService";
const FILTER: &str = r#"<intent-filter><action android:name="com.google.android.gms.wearable."#;
const DATA: &str = r#"<data android:scheme="wear" android:host="*" android:path"#;
const EVENTS: &str = "com.google.android.gms.wearable.";
const ATTRIBUTE: &str = "A: http://schemas.android.com/apk/res/android:";
const NAME: &str = "name(0x01010003)=";
const PATH: &str = "path(0x0101002a)=";
const PREFIX: &str = "pathPrefix(0x0101002b)=";

#[derive(PartialEq)]
pub(super) struct Listener {
    name: String,
    path: String,
    prefix: bool,
    requests: bool,
    capability: Option<String>,
}

pub(super) fn declared(app: &Path, config: &serde_json::Value) -> Result<Option<Listener>> {
    if config["host"]["android"]["wearableListenerService"].is_null() {
        return Ok(None);
    }
    let manifest = crate::hybrid_verify::app_manifest(app)?;
    Ok(listener(&manifest))
}

fn listener(manifest: &contract::Manifest) -> Option<Listener> {
    let row = &manifest.json["host"]["android"]["wearableListenerService"];
    Some(Listener {
        name: row["name"].as_str()?.into(),
        path: row["path"].as_str()?.into(),
        prefix: row["prefix"] == true,
        requests: row["requests"] == true,
        capability: row["capability"].as_str().map(str::to_owned),
    })
}

pub(super) fn is_listener(component: &Component) -> bool {
    let own = |filter: &String| filter.starts_with(FILTER) && filter.contains(DATA);
    !component.filters.is_empty() && component.filters.iter().all(own)
}

impl Listener {
    /// The events of each filter, and the attribute that names their path.
    fn filters(&self) -> Vec<(Vec<&'static str>, &'static str, String)> {
        let mut events = vec!["DATA_CHANGED"];
        events.extend(self.requests.then_some("REQUEST_RECEIVED"));
        let key = if self.prefix { "pathPrefix" } else { "path" };
        let mut filters = vec![(events, key, self.path.clone())];
        if let Some(capability) = &self.capability {
            filters.push((vec!["CAPABILITY_CHANGED"], "path", format!("/{capability}")));
        }
        filters
    }

    /// What aapt2 prints for the service, without line numbers and raw values.
    fn packaged(&self) -> Vec<String> {
        let row = |depth: usize, text: String| format!("{:depth$}{text}", "");
        let attribute =
            |depth: usize, key: &str, value: &str| row(depth, format!("{ATTRIBUTE}{key}{value}"));
        let text =
            |depth: usize, key: &str, value: &str| attribute(depth, key, &format!("\"{value}\""));
        let mut rows = vec![
            row(10, "E: service".into()),
            text(12, NAME, &self.name),
            attribute(12, "exported(0x01010010)=", "true"),
        ];
        for (events, key, path) in self.filters() {
            rows.push(row(14, "E: intent-filter".into()));
            for event in events {
                rows.push(row(18, "E: action".into()));
                rows.push(text(20, NAME, &format!("{EVENTS}{event}")));
            }
            rows.push(row(18, "E: data".into()));
            rows.push(text(20, "scheme(0x01010027)=", "wear"));
            rows.push(text(20, "host(0x01010028)=", "*"));
            let key = if key == "path" { PATH } else { PREFIX };
            rows.push(text(20, key, &path));
        }
        rows
    }

    /// Read the listener that `rows` declare, if they declare exactly one.
    fn read(rows: &[String]) -> Option<Self> {
        let values = |key: &str| -> Vec<&str> {
            rows.iter()
                .filter_map(|row| row.trim_start().strip_prefix(ATTRIBUTE)?.strip_prefix(key))
                .filter_map(quoted)
                .collect()
        };
        let (names, paths, prefixes) = (values(NAME), values(PATH), values(PREFIX));
        let event = |name: &str| names.contains(&&*format!("{EVENTS}{name}"));
        let listener = Self {
            name: names.first()?.to_string(),
            path: prefixes.first().or(paths.first())?.to_string(),
            prefix: !prefixes.is_empty(),
            requests: event("REQUEST_RECEIVED"),
            capability: match event("CAPABILITY_CHANGED") {
                true => Some(paths.last()?.strip_prefix('/')?.into()),
                false => None,
            },
        };
        let whole = listener.path.starts_with('/') && listener.packaged() == rows;
        whole.then_some(listener)
    }

    pub(super) fn check(&self, libraries: &mut Libraries, linked: bool) {
        if !linked {
            libraries.refusals.push(format!(
                "host.android.wearableListenerService names {} but the app links no local Android module. Import a call or a view of the module that defines this class in the app.",
                self.name
            ));
        } else if !libraries.has_wear_library {
            libraries.refusals.push(format!(
                "host.android.wearableListenerService names {}. Add {LIBRARY} to the SDK of a linked Android module or supply its AARs beside the module's Kotlin.",
                self.name
            ));
        }
    }

    pub(super) fn stage(self, dir: &Path, libraries: &mut Libraries, linked: bool) -> Result<()> {
        self.check(libraries, linked);
        write(
            dir,
            "WearDataService.kt",
            include_str!("WearDataService.kt"),
        )?;
        let filters = self.filters().into_iter().map(|(events, key, path)| {
            let actions = events.iter().map(|event| format!(r#"<action android:name="{EVENTS}{event}"/>"#));
            let actions = String::from_iter(actions);
            format!(
                r#"<intent-filter>{actions}<data android:scheme="wear" android:host="*" android:{key}="{path}"/></intent-filter>"#
            )
        });
        let filters = filters.collect();
        libraries.declare(Component {
            element: "service".into(),
            name: self.name,
            attributes: [("exported".into(), "true".into())].into(),
            metadata: Default::default(),
            properties: Default::default(),
            filters,
        });
        Ok(())
    }
}

/// Check the service in the signed APK, including when only the APK is available.
pub(crate) fn verify(tree: &str, manifest: Option<&contract::Manifest>) -> Result<()> {
    const ERROR: &str =
        "The APK disagrees with host.android.wearableListenerService. Rebuild the APK.";
    let expected = manifest.and_then(listener);
    let event = format!("{ATTRIBUTE}{NAME}\"{EVENTS}DATA_CHANGED\"");
    let mut found = false;
    let row = |line: &str| {
        line.split_once(" (")
            .map_or(line, |(row, _)| row)
            .to_owned()
    };
    let mut lines = tree.lines().peekable();
    while let Some(line) = lines.next() {
        if !line.starts_with("          E: service ") {
            continue;
        }
        let mut rows = vec![row(line)];
        while let Some(line) = lines.next_if(|line| line.starts_with("           ")) {
            rows.push(row(line));
        }
        if !rows.iter().any(|row| row.ends_with(&event)) {
            continue;
        }
        let packaged = Listener::read(&rows).ok_or(ERROR)?;
        if found
            || expected
                .as_ref()
                .is_some_and(|listener| *listener != packaged)
        {
            return Err(ERROR.into());
        }
        found = true;
    }
    if manifest.is_some() && found != expected.is_some() {
        return Err(ERROR.into());
    }
    Ok(())
}
