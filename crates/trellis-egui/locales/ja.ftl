# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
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

trellis-close = 閉じる
trellis-cancel = キャンセル
trellis-ok = OK
trellis-browse = 参照…
trellis-copy = コピー
trellis-save = 保存
trellis-delete = 削除
trellis-remove = 削除
trellis-rename = 名前を変更
trellis-edit = 編集
trellis-apply = 適用
trellis-refresh = 更新
trellis-retry = 再試行
trellis-notifications = 通知
trellis-notifications-clear = すべての通知をクリア
trellis-notifications-none = 新しい通知はありません

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = 縮小
trellis-view-zoom-in = 拡大
trellis-view-actual-size = 実際のピクセル（100%）
trellis-view-fit = ウィンドウに合わせる
trellis-view-navigator = ナビゲーター
# The live view's status and figures.
trellis-live-waiting = フレーム待機中
trellis-live-connecting = 接続中…
trellis-live-playing = 再生中
trellis-live-paused = 一時停止
trellis-live-no-signal = 信号なし
trellis-live-error = エラー
trellis-live-error-detail = エラー：{ $reason }
trellis-live-fps = { $fps } fps
trellis-live-dropped = ドロップ { $count }
trellis-shortcuts = ショートカット
trellis-shortcuts-hint = キーをクリックしてから新しいキーを押してください（Esc で取り消し）。
trellis-shortcuts-reset-all = すべて既定に戻す
trellis-shortcut-conflict = { $keys } はすでに「{ $action }」に使われています。別のキーを選んでください。
trellis-shortcut-press = キーを押してください…
trellis-shortcut-change = このキーを変更
trellis-shortcut-reset = 既定に戻す
trellis-markdown-diagram-unsupported = 描画できるのは flowchart だけです。図のソース：
trellis-markdown-diagram-too-large = フローチャートが大きすぎるため描画しません。図のソース：
trellis-markdown-too-long = ドキュメントが長すぎるため、残りは表示しません。

trellis-chart-scatter = 散布図
trellis-chart-line = 折れ線グラフ
trellis-chart-hist = ヒストグラム
trellis-chart-kde = 密度プロット
trellis-chart-ecdf = 累積分布
trellis-chart-bar = 棒グラフ
trellis-chart-count = 件数グラフ
trellis-chart-box = 箱ひげ図
trellis-chart-violin = バイオリン図
trellis-chart-heatmap = ヒートマップ
trellis-chart-reg = 回帰プロット
trellis-chart-other = その他
trellis-chart-count-label = 件数
trellis-chart-density = 密度
trellis-chart-probability = 確率
trellis-chart-proportion = 割合
trellis-chart-bin-start = 区間の始まり
trellis-chart-bin-end = 区間の終わり
trellis-chart-interval-low = { $interval }下限
trellis-chart-interval-high = { $interval }上限
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = 値の数
trellis-chart-ci = { $level }% 区間
trellis-chart-sd = ± { $scale } 標準偏差
trellis-chart-median = 中央値
trellis-chart-q1 = 第 1 四分位数
trellis-chart-q3 = 第 3 四分位数
trellis-chart-whisker-low = 下ひげ
trellis-chart-whisker-high = 上ひげ
trellis-chart-outliers = 外れ値
trellis-chart-fitted = 当てはめ値
trellis-chart-table-view = 表で表示
trellis-chart-chart-view = グラフで表示
trellis-chart-follow-resume = ライブに戻る
trellis-chart-range = 表示範囲
trellis-chart-range-value = { $low } ～ { $high }
trellis-chart-range-hint = 端をドラッグすると片側、間の帯をドラッグすると両側を動かします。ダブルクリックでリセット。キー：左右キーで範囲を移動、Shift と併用で狭める・広げる、Ctrl と併用で大きく動かす。Home でリセット。
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = 表示する値がありません
trellis-chart-summary = { $kind }、系列数：{ $series }。{ $x }{ $y }
trellis-chart-axis-range = { $axis } は { $low } から { $high }。
trellis-chart-axis-categories = { $axis }：{ $count } 個のカテゴリ。
trellis-chart-no-data = 描画するものがありません：表示する値がありません。
trellis-chart-error = このグラフは描画できません：{ $reason }
trellis-chart-error-missing-column = 列「{ $column }」がありません。
trellis-chart-error-not-numeric = 列「{ $column }」は数値ではありません。
trellis-chart-error-not-categorical = 列「{ $column }」はカテゴリではありません。
trellis-chart-error-frame = データに問題があります（{ $detail }）。
trellis-chart-error-missing = { $mapping } に割り当てる列が必要です。
trellis-chart-error-unsupported = { $mapping } に割り当てる列は受け付けません。
trellis-chart-error-too-few = 値が少なくとも { $needed } 個必要ですが、{ $found } 個です。
trellis-chart-error-no-variance = 値にばらつきがありません。
trellis-chart-error-parameter = { $name } が範囲外です。
trellis-chart-error-too-many-bins = 描画できる数を超える区間が必要になります。
