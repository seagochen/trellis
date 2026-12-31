//! A server's host key, before it is trusted or replaced: what the dialog says and shows,
//! the same in every program built on Trellis.
//! The program draws the dialog around it, its buttons and what they do: [`title`],
//! [`body`] and [`go_label`] are its parts. Its words are Trellis's own, in eight
//! languages ([`crate::words`]).

use egui::{Response, RichText, Ui};
use trellis_i18n::Arg;

use crate::look::{Palette, RADIUS_SMALL, SPACE_M, SPACE_S, SPACE_XS};

/// What the host presented and what is known of it: `host` as people write it (the port
/// only when not 22), whether its key `changed`, the keys recorded for it and the one
/// presented (`(type, fingerprint)`), the known-hosts file it is written to, whether a
/// terminal's `ssh` reads that file too, and the last error, if any. `known_hosts` is empty where
/// people have no files and no terminal of their own, a tablet: the app then says that it remembers
/// the key, and names no file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HostKeyFacts {
    pub host: String,
    pub changed: bool,
    pub recorded: Vec<(String, String)>,
    pub presented: (String, String),
    pub known_hosts: String,
    pub shared_with_terminal: bool,
    pub error: Option<String>,
}

/// `hostname` with `port` when it is not SSH's own (22, or 0 for none), as OpenSSH writes it:
/// an IPv6 address (a name with a colon) in brackets before its port, `[::1]:2222`.
pub fn host_text(hostname: &str, port: u16) -> String {
    if matches!(port, 22 | 0) {
        hostname.to_string()
    } else if hostname.contains(':') {
        format!("[{hostname}]:{port}")
    } else {
        format!("{hostname}:{port}")
    }
}

/// A key type as people read it: `ssh-ed25519` as `ED25519`, `ecdsa-sha2-nistp256` as it is.
pub fn key_name(key_type: &str) -> String {
    key_type.trim_start_matches("ssh-").trim_end_matches("@openssh.com").to_uppercase()
}

/// Trellis's message `id` with `args`.
fn say(id: &str, args: &[(&str, Arg)]) -> String {
    crate::words().text_with(id, args)
}

/// The dialog's title: a first connection, or a key that changed.
pub fn title_text(facts: &HostKeyFacts) -> String {
    let id = if facts.changed { "trellis-hostkey-changed-title" } else { "trellis-hostkey-first-title" };
    say(id, &[("host", facts.host.clone().into())])
}

/// [`title_text`], a changed key's in `palette`'s danger colour.
pub fn title(facts: &HostKeyFacts, palette: &Palette) -> RichText {
    let text = RichText::new(title_text(facts));
    if facts.changed { text.color(palette.danger) } else { text }
}

/// The button that goes ahead: trust, or replace the recorded key.
pub fn go_label(facts: &HostKeyFacts) -> String {
    say(if facts.changed { "trellis-hostkey-replace" } else { "trellis-hostkey-trust" }, &[])
}

/// The dialog's body: what the host's key means (a warning when it changed), the
/// fingerprints to compare, what trusting writes where, and the last error. The response is
/// the whole body's.
pub fn body(ui: &mut Ui, facts: &HostKeyFacts) -> Response {
    ui.scope(|ui| {
        let colours = Palette::of(ui);
        let (key_type, fingerprint) = &facts.presented;
        let paragraph = |ui: &mut Ui, text: String, colour| {
            ui.add(egui::Label::new(RichText::new(text).color(colour)).wrap());
        };
        let on_device = facts.known_hosts.is_empty();
        let either = |device, desktop| say(if on_device { device } else { desktop }, &[]);
        ui.add_space(SPACE_S);
        if facts.changed {
            let warning = either("trellis-hostkey-changed-warning-device", "trellis-hostkey-changed-warning");
            paragraph(ui, warning, colours.text);
            ui.add_space(SPACE_M);
            for (recorded_type, recorded) in &facts.recorded {
                let label = say("trellis-hostkey-recorded", &[("key_type", key_name(recorded_type).into())]);
                fingerprint_row(ui, &colours, &label, recorded);
            }
            let label = say("trellis-hostkey-current", &[("key_type", key_name(key_type).into())]);
            fingerprint_row(ui, &colours, &label, fingerprint);
            ui.add_space(SPACE_M);
            paragraph(ui, say("trellis-hostkey-changed-steps", &[]), colours.text_muted);
        } else {
            paragraph(ui, either("trellis-hostkey-unknown-device", "trellis-hostkey-unknown"), colours.text);
            ui.add_space(SPACE_M);
            let label = say("trellis-hostkey-fingerprint", &[("key_type", key_name(key_type).into())]);
            fingerprint_row(ui, &colours, &label, fingerprint);
            ui.add_space(SPACE_M);
            let hint = match facts.shared_with_terminal {
                _ if on_device => "trellis-hostkey-trust-hint-device",
                true => "trellis-hostkey-trust-hint",
                false => "trellis-hostkey-trust-hint-app",
            };
            let text = say(hint, &[("known_hosts", facts.known_hosts.clone().into())]);
            ui.add(egui::Label::new(RichText::new(text).small().color(colours.text_muted)).wrap());
        }
        if let Some(error) = &facts.error {
            ui.add_space(SPACE_S);
            ui.add(egui::Label::new(RichText::new(error).small().color(colours.danger)).wrap());
        }
    })
    .response
}

/// A fingerprint under its label, in a box people can select it from.
#[expect(
    clippy::disallowed_methods,
    reason = "a Trellis surface: egui's Frame made here in the look's colours and margins"
)]
fn fingerprint_row(ui: &mut Ui, colours: &Palette, label: &str, fingerprint: &str) {
    ui.label(RichText::new(label).small().color(colours.text_muted));
    egui::Frame::new().fill(colours.muted).corner_radius(RADIUS_SMALL).inner_margin(SPACE_S).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.add(egui::Label::new(RichText::new(fingerprint).monospace().color(colours.text)).selectable(true).wrap());
    });
    ui.add_space(SPACE_XS);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::texts;

    fn facts(changed: bool) -> HostKeyFacts {
        HostKeyFacts {
            host: host_text("gpu", 2222),
            changed,
            recorded: vec![("ssh-rsa".into(), "SHA256:old".into())],
            presented: ("ssh-ed25519".into(), "SHA256:new".into()),
            known_hosts: "~/.ssh/known_hosts".into(),
            shared_with_terminal: true,
            error: changed.then(|| "boom".to_string()),
        }
    }

    #[test]
    fn hosts_and_key_types_are_written_as_people_read_them() {
        assert_eq!(host_text("gpu", 22), "gpu");
        assert_eq!(host_text("gpu", 0), "gpu");
        assert_eq!(host_text("gpu", 2222), "gpu:2222");
        assert_eq!(key_name("ssh-ed25519"), "ED25519");
        assert_eq!(key_name("sk-ssh-ed25519@openssh.com"), "SK-SSH-ED25519");
        assert_eq!(key_name("ecdsa-sha2-nistp256"), "ECDSA-SHA2-NISTP256");
    }

    /// An IPv6 address with a port is bracketed as OpenSSH writes it, so the port cannot be read
    /// as the address's last group; without a port, and for names and IPv4, nothing is added.
    #[test]
    fn an_ipv6_address_with_a_port_is_bracketed() {
        assert_eq!(host_text("::1", 2222), "[::1]:2222");
        assert_eq!(host_text("fe80::1%eth0", 2200), "[fe80::1%eth0]:2200");
        assert_eq!(host_text("2001:db8::7", 22), "2001:db8::7");
        assert_eq!(host_text("192.0.2.7", 2222), "192.0.2.7:2222");
    }

    #[test]
    fn the_words_name_the_host_in_every_language() {
        for language in trellis_i18n::LANGUAGES {
            trellis_i18n::set_thread_language(Some(language));
            for changed in [false, true] {
                assert!(title_text(&facts(changed)).contains("gpu:2222"), "{language}");
                assert!(!go_label(&facts(changed)).starts_with("trellis-"), "{language}");
            }
        }
        trellis_i18n::set_thread_language(Some("en"));
        assert_eq!(title_text(&facts(false)), "First connection to gpu:2222");
        assert_eq!(go_label(&facts(true)), "Replace the key and connect");
    }

    /// The body shows the fingerprints to compare, each whole in a text of its own under the
    /// key type's label: the presented one for a first key; the recorded and the presented
    /// one for a changed key, with the error.
    #[test]
    fn the_body_shows_the_fingerprints_to_compare() {
        trellis_i18n::set_thread_language(Some("en"));
        let ctx = egui::Context::default();
        for changed in [false, true] {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                body(ui, &facts(changed));
            });
            output.textures_delta.clear();
            let shown = texts(&output.shapes);
            let at = |wanted: &str| shown.iter().position(|text| text == wanted);
            let presented = at("SHA256:new").unwrap_or_else(|| panic!("no presented fingerprint in {shown:?}"));
            assert!(shown[presented - 1].contains("ED25519"), "{shown:?}");
            if changed {
                let recorded = at("SHA256:old").unwrap_or_else(|| panic!("no recorded fingerprint in {shown:?}"));
                assert!(shown[recorded - 1].contains("RSA") && recorded < presented, "{shown:?}");
                assert!(at("boom").is_some(), "{shown:?}");
            } else {
                assert!(at("SHA256:old").is_none(), "{shown:?}");
                assert!(shown.iter().any(|text| text.contains("~/.ssh/known_hosts")), "{shown:?}");
            }
        }
    }
    /// Where people have no files, none is named, for a first key and for one that changed.
    #[test]
    fn a_device_without_files_names_none() {
        let ctx = egui::Context::default();
        for language in trellis_i18n::LANGUAGES {
            trellis_i18n::set_thread_language(Some(language));
            for changed in [false, true] {
                let facts = HostKeyFacts { known_hosts: String::new(), shared_with_terminal: false, ..facts(changed) };
                let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                    body(ui, &facts);
                });
                output.textures_delta.clear();
                let shown = texts(&output.shapes).join("\n");
                let named = ["known_hosts", "ssh ", "trellis-"].iter().any(|word| shown.contains(word));
                assert!(!named, "{language}: {shown}");
            }
        }
    }
}
