# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = 最小化
trellis-window-maximize = 最大化
trellis-window-restore = 元のサイズに戻す
trellis-window-close = 閉じる

trellis-hostkey-changed-title = { $host } のホストフィンガープリントが変わりました
trellis-hostkey-changed-warning = このホストが今提示している鍵は、known_hosts に記録されたものと異なります。サーバーの再インストールや鍵の変更のほか、誰かがこの接続を傍受している（中間者攻撃）可能性もあります。原因を確認するまで接続しないでください。
trellis-hostkey-recorded = 記録済み（{ $key_type }）
trellis-hostkey-current = 現在（{ $key_type }）
trellis-hostkey-changed-steps = 新しいフィンガープリントをサーバーの管理者に確認してください。安全だと確認できた場合にのみ、古い記録を置き換えてください。
trellis-hostkey-replace = 鍵を置き換えて接続
trellis-hostkey-first-title = { $host } への初回接続
trellis-hostkey-unknown = このホストの身元を確認できません。known_hosts にまだ記録がありません。
trellis-hostkey-fingerprint = { $key_type } フィンガープリント
trellis-hostkey-trust-hint = わからない場合は、このフィンガープリントをサーバー管理者に確認してください。信頼すると鍵が { $known_hosts } に書き込まれ、以後このアプリでもターミナルの ssh でもこのホストについて確認されなくなります。
trellis-hostkey-trust-hint-app = わからない場合は、このフィンガープリントをサーバー管理者に確認してください。信頼すると鍵が { $known_hosts } に書き込まれ、以後このアプリではこのホストについて確認されなくなります。この記録はアプリ専用で、ターミナルの ssh は読み込みません。
trellis-hostkey-trust = 信頼して接続
