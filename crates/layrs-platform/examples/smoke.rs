use std::sync::mpsc;

use layrs_core::style::Decl;
use layrs_core::{Command, Kind, next_id};
use layrs_platform::{Inbox, WindowConfig, run};

fn main() {
    let inbox = Inbox::default();
    let decl = Decl::parse(&[("w".into(), 120.0.into())]).unwrap();
    inbox.push(vec![Command::Create {
        id: next_id(),
        parent: None,
        index: None,
        kind: Kind::Button,
        decl,
        text: Some("Hola".into()),
        clickable: true,
    }]);
    let (tx, _rx) = mpsc::channel();
    let config = WindowConfig {
        title: "smoke".into(),
        width: 320.0,
        height: 200.0,
        reply_wait: std::time::Duration::from_millis(32),
        render: Default::default(),
        icon: None,
    };
    run(config, &inbox, tx).unwrap();
}
