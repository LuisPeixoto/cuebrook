//! The real server, with its redirections and its certificate as each system checks it: 78 MB, so it runs with `--ignored`.

use std::sync::atomic::{AtomicBool, Ordering};

use cuebrook_models::{Folder, ModelError, Network, State, catalogue};

#[test]
#[ignore = "downloads 78 MB"]
fn the_smallest_model_arrives_in_two_visits() {
    let dir = tempfile::tempdir().unwrap();
    let (folder, network) = (Folder::new(dir.path()), Network::default());
    let model = catalogue().iter().min_by_key(|model| model.size).unwrap();
    let stop = AtomicBool::new(false);
    let first = folder.download(model, &network, &stop, |bytes| stop.store(bytes > model.size / 3, Ordering::Relaxed));
    assert!(matches!(first, Err(ModelError::Cancelled)), "{first:?}");
    assert!(matches!(folder.state(model), State::Partial { bytes } if bytes > model.size / 3));
    let mut lowest = u64::MAX;
    folder.download(model, &network, &AtomicBool::new(false), |bytes| lowest = lowest.min(bytes)).unwrap();
    assert!(lowest > model.size / 3, "it went on from where it stopped");
    assert_eq!(folder.state(model), State::Installed);
}
