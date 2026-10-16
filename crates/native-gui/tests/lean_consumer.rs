//! Regression coverage for the consumer graph, not workspace feature unification.

use std::path::PathBuf;
use std::process::Command;

fn tree(features: Option<&str>) -> String {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/lean-consumer/Cargo.toml");
    let mut command = Command::new(env!("CARGO"));
    command.args([
        "tree",
        "--manifest-path",
        manifest.to_str().unwrap(),
        "--no-default-features",
        "--edges",
        "normal,features",
    ]);
    if let Some(features) = features {
        command.args(["--features", features]);
    }
    let output = command.output().expect("run isolated consumer cargo tree");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn core_features(features: Option<&str>) -> Vec<String> {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/lean-consumer/Cargo.toml");
    let mut command = Command::new(env!("CARGO"));
    command.args([
        "metadata",
        "--manifest-path",
        manifest.to_str().unwrap(),
        "--no-default-features",
        "--format-version",
        "1",
    ]);
    if let Some(features) = features {
        command.args(["--features", features]);
    }
    let output = command.output().expect("read isolated consumer features");
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let metadata: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    let core_id = &metadata["packages"]
        .as_array()
        .unwrap()
        .iter()
        .find(|package| package["name"] == "native-gui-core")
        .unwrap()["id"];
    let core = metadata["resolve"]["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| &node["id"] == core_id)
        .unwrap();
    core["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|feature| feature.as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn no_default_consumer_does_not_pull_mock_or_core_modules() {
    let bare = tree(None);
    assert!(bare.contains("native-gui-core v"), "{bare}");
    for unwanted in [
        "native-gui-mock",
        "serde",
        "native-gui-core feature \"default\"",
        "native-gui-core feature \"full\"",
        "native-gui-core feature \"i18n\"",
        "native-gui-core feature \"window-state\"",
        "native-gui-core feature \"bindings\"",
        "native-gui-core feature \"routes\"",
        "native-gui-core feature \"async\"",
        "native-gui-core feature \"displays\"",
        "native-gui-core feature \"declarative\"",
    ] {
        assert!(!bare.contains(unwanted), "unexpected {unwanted}:\n{bare}");
    }

    let mock = tree(Some("mock"));
    assert!(mock.contains("native-gui-mock v"), "{mock}");
    assert!(
        mock.contains("native-gui-core feature \"displays\""),
        "{mock}"
    );
    assert!(!mock.contains("native-gui-core feature \"full\""), "{mock}");
    assert!(!mock.contains("serde"), "{mock}");

    let full = tree(Some("full"));
    assert!(full.contains("native-gui-mock v"), "{full}");
    assert!(!full.contains("serde"), "{full}");
    let serde = tree(Some("serde"));
    assert!(serde.contains("serde"), "{serde}");
    assert!(core_features(None).is_empty());
    assert_eq!(core_features(Some("mock")), ["displays"]);
    let full_features = core_features(Some("full"));
    assert!(
        !full_features.iter().any(|feature| feature == "serde"),
        "serde must remain opt-in: {full_features:?}"
    );
    for module in [
        "i18n",
        "window-state",
        "bindings",
        "routes",
        "async",
        "displays",
        "declarative",
    ] {
        assert!(
            full_features.iter().any(|feature| feature == module),
            "missing {module}: {full_features:?}"
        );
    }
    let serde_features = core_features(Some("serde"));
    assert!(
        serde_features.iter().any(|feature| feature == "serde"),
        "explicit serde feature was not forwarded: {serde_features:?}"
    );
}

#[cfg(target_os = "macos")]
#[test]
fn cocoa_only_consumer_does_not_pull_mock_or_full_core() {
    let cocoa = tree(Some("cocoa-backend"));
    assert!(cocoa.contains("native-gui-cocoa v"), "{cocoa}");
    assert!(
        cocoa.contains("native-gui-core feature \"displays\""),
        "{cocoa}"
    );
    assert!(!cocoa.contains("native-gui-mock"), "{cocoa}");
    assert!(!cocoa.contains("serde"), "{cocoa}");
    assert!(
        !cocoa.contains("native-gui-core feature \"full\""),
        "{cocoa}"
    );
    assert_eq!(core_features(Some("cocoa-backend")), ["displays"]);
}
