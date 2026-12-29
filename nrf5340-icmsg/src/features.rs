
#[path = "features/bt-hci-transport.rs"] mod bt_hci_transport;

// we use the `unsafe` code internally, so the feature controls whether its exported
#[cfg(feature = "unsafe")]
pub mod r#unsafe;
#[cfg(not(feature = "unsafe"))]
pub(crate) mod r#unsafe;

