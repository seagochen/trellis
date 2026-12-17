# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = 最小化
trellis-window-maximize = 最大化
trellis-window-restore = 還原
trellis-window-close = 關閉

trellis-hostkey-changed-title = { $host } 的主機指紋已變更
trellis-hostkey-changed-warning = 這台主機現在出示的金鑰，與 known_hosts 中記錄的不同。可能是伺服器重灌或更換了金鑰，也可能有人正在攔截這個連線（中間人攻擊）。在確認原因之前，不要連線。
trellis-hostkey-recorded = 已記錄（{ $key_type }）
trellis-hostkey-current = 現在（{ $key_type }）
trellis-hostkey-changed-steps = 請先向伺服器管理員核對新的指紋。確認安全後，才取代舊的記錄。
trellis-hostkey-replace = 取代金鑰並連線
trellis-hostkey-first-title = 首次連線 { $host }
trellis-hostkey-unknown = 無法確認這台主機的身分：known_hosts 中還沒有它的記錄。
trellis-hostkey-fingerprint = { $key_type } 指紋
trellis-hostkey-trust-hint = 如果不確定，請向伺服器管理員核對這個指紋。信任後，這把金鑰寫入 { $known_hosts }，以後本應用程式和終端機 ssh 連線這台主機都不再詢問。
trellis-hostkey-trust-hint-app = 如果不確定，請向伺服器管理員核對這個指紋。信任後，這把金鑰寫入 { $known_hosts }，以後本應用程式連線這台主機不再詢問。這份記錄只供本應用程式使用，終端機裡的 ssh 不會讀取。
trellis-hostkey-trust = 信任並連線
