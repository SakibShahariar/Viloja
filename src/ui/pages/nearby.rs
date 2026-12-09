use super::super::components::{page_heading, render_nearby_devices, DeviceSelection, FlowRows};
use crate::backend;
use adw::prelude::*;

/// Widgets whose state is updated by discovery events in the application layer.
pub(in crate::ui) struct NearbyPage {
    pub(in crate::ui) page: gtk::ScrolledWindow,
    pub(in crate::ui) discovery_status: gtk::Label,
    pub(in crate::ui) discovery_spinner: gtk::Spinner,
    pub(in crate::ui) refresh_button: gtk::Button,
    pub(in crate::ui) empty_state: adw::StatusPage,
    pub(in crate::ui) clamp: adw::Clamp,
    pub(in crate::ui) content: gtk::Box,
    pub(in crate::ui) header: gtk::Box,
    pub(in crate::ui) header_spacer: gtk::Box,
}

/// Compose the Nearby scanner while leaving backend lifecycle and event handling
/// in the application module.
pub(in crate::ui) fn build(
    discovery_active: bool,
    device_flow: &gtk::ListBox,
    device_rows: &FlowRows,
    known_devices: &std::rc::Rc<
        std::cell::RefCell<std::collections::HashMap<backend::DeviceId, backend::Device>>,
    >,
    backend_registry: &std::rc::Rc<std::cell::RefCell<backend::BackendRegistry>>,
    nearby_click: &std::rc::Rc<std::cell::RefCell<Option<Box<dyn Fn(DeviceSelection)>>>>,
) -> NearbyPage {
    let page = gtk::ScrolledWindow::builder()
        .vexpand(true)
        .hexpand(true)
        .build();
    let clamp = adw::Clamp::builder()
        .maximum_size(980)
        .margin_start(24)
        .margin_end(24)
        .margin_top(24)
        .margin_bottom(32)
        .build();
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(20)
        .build();
    let discovery_status = gtk::Label::builder()
        .label(if discovery_active {
            "Scanning for nearby devices…"
        } else {
            "No sharing backends available."
        })
        .css_classes(["dim-label"])
        .xalign(0.0)
        .hexpand(true)
        .build();
    let discovery_spinner = gtk::Spinner::builder()
        .width_request(18)
        .height_request(18)
        .visible(discovery_active)
        .build();
    if discovery_active {
        discovery_spinner.start();
    }
    let status_row = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(10)
        .valign(gtk::Align::Center)
        .css_classes(["viloja-discovery-status"])
        .build();
    status_row.append(&discovery_spinner);
    status_row.append(&discovery_status);
    let refresh_button = gtk::Button::builder()
        .label("Scan again")
        .css_classes(["suggested-action"])
        .sensitive(false)
        .valign(gtk::Align::Center)
        .build();
    let header = gtk::Box::builder()
        .orientation(gtk::Orientation::Horizontal)
        .spacing(12)
        .build();
    header.append(&page_heading(
        "Share with nearby devices",
        "Select a device to prepare a transfer. Nothing is sent until you confirm.",
    ));
    let header_spacer = gtk::Box::builder().hexpand(true).build();
    header.append(&header_spacer);
    header.append(&refresh_button);
    content.append(&header);
    content.append(&status_row);
    content.append(
        &gtk::Label::builder()
            .label("Available devices")
            .css_classes(["title-3"])
            .xalign(0.0)
            .build(),
    );
    let empty_state = adw::StatusPage::builder()
        .icon_name("network-workgroup-symbolic")
        .title("No devices found yet")
        .description("Keep the receiving device awake and visible. It will appear here when an available sharing backend discovers it.")
        .visible(false)
        .vexpand(true)
        .build();
    content.append(&empty_state);
    content.append(device_flow);
    clamp.set_child(Some(&content));
    page.set_child(Some(&clamp));

    render_nearby_devices(
        device_flow,
        device_rows,
        &empty_state,
        &known_devices.borrow(),
        &backend_registry.borrow(),
        nearby_click,
    );

    NearbyPage {
        page,
        discovery_status,
        discovery_spinner,
        refresh_button,
        empty_state,
        clamp,
        content,
        header,
        header_spacer,
    }
}
