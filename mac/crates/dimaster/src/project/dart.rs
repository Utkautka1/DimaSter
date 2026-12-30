//! Dart и Flutter: `pubspec.yaml` решает, чем запускать.

use super::source::Source;

fn is_flutter(source: &Source) -> bool {
    let Some(pubspec) = source.yaml(&["pubspec.yaml"]) else {
        return false;
    };
    let dependencies = pubspec.get("dependencies");
    pubspec.get("flutter").is_some() || dependencies.and_then(|d| d.get("flutter")).is_some()
}

pub(super) fn commands(source: &Source) -> Vec<String> {
    if !source.exists("pubspec.yaml") {
        return Vec::new();
    }
    let list: &[&str] = match is_flutter(source) {
        true => &[
            "flutter pub get",
            "flutter run",
            "flutter test",
            "flutter build apk",
            "flutter analyze",
        ],
        false => &[
            "dart pub get",
            "dart run",
            "dart test",
            "dart analyze",
            "dart format .",
        ],
    };
    list.iter().map(|c| (*c).to_owned()).collect()
}
