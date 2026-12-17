# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = 最小化
trellis-window-maximize = 最大化
trellis-window-restore = 还原
trellis-window-close = 关闭

trellis-hostkey-changed-title = { $host } 的主机指纹已改变
trellis-hostkey-changed-warning = 这台主机现在出示的密钥，与 known_hosts 中记录的不同。可能是服务器重装或更换了密钥，也可能有人正在拦截这个连接（中间人攻击）。在确认原因之前，不要连接。
trellis-hostkey-recorded = 已记录（{ $key_type }）
trellis-hostkey-current = 现在（{ $key_type }）
trellis-hostkey-changed-steps = 请先向服务器管理员核对新的指纹。确认安全后，才替换旧的记录。
trellis-hostkey-replace = 替换密钥并连接
trellis-hostkey-first-title = 首次连接 { $host }
trellis-hostkey-unknown = 无法确认这台主机的身份：known_hosts 中还没有它的记录。
trellis-hostkey-fingerprint = { $key_type } 指纹
trellis-hostkey-trust-hint = 如果不确定，请向服务器管理员核对这个指纹。信任后，这把密钥写入 { $known_hosts }，以后本应用和终端 ssh 连接这台主机都不再询问。
trellis-hostkey-trust-hint-app = 如果不确定，请向服务器管理员核对这个指纹。信任后，这把密钥写入 { $known_hosts }，以后本应用连接这台主机不再询问。这份记录只供本应用使用，终端里的 ssh 不会读取。
trellis-hostkey-trust = 信任并连接
