# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = Minimize
trellis-window-maximize = Maximize
trellis-window-restore = Restore
trellis-window-close = Close

trellis-hostkey-changed-title = The host fingerprint of { $host } has changed
trellis-hostkey-changed-warning = The key this host shows now differs from the one recorded in known_hosts. The server may have been reinstalled or given a new key, or someone may be intercepting this connection (a man-in-the-middle attack). Do not connect until you know why.
trellis-hostkey-recorded = Recorded ({ $key_type })
trellis-hostkey-current = Now ({ $key_type })
trellis-hostkey-changed-steps = Check the new fingerprint with the server's administrator. Replace the old record only once you are sure it is safe.
trellis-hostkey-replace = Replace the key and connect
trellis-hostkey-first-title = First connection to { $host }
trellis-hostkey-unknown = This host's identity cannot be confirmed: known_hosts has no record of it yet.
trellis-hostkey-fingerprint = { $key_type } fingerprint
trellis-hostkey-trust-hint = If you are not sure, check this fingerprint with the server's administrator. Once trusted, the key is written to { $known_hosts }, and neither this app nor ssh in a terminal asks about this host again.
trellis-hostkey-trust-hint-app = If you are not sure, check this fingerprint with the server's administrator. Once trusted, the key is written to { $known_hosts } and this app does not ask about this host again. This record is the app's own: ssh in a terminal does not read it.
trellis-hostkey-trust = Trust and connect
