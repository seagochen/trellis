# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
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

trellis-close = 關閉
trellis-cancel = 取消
trellis-ok = 確定
trellis-browse = 瀏覽…
trellis-copy = 複製
trellis-save = 儲存
trellis-delete = 刪除
trellis-remove = 移除
trellis-rename = 重新命名
trellis-edit = 編輯
trellis-apply = 套用
trellis-refresh = 重新整理
trellis-retry = 重試
trellis-notifications = 通知
trellis-notifications-clear = 清除所有通知
trellis-notifications-none = 沒有新通知

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = 縮小
trellis-view-zoom-in = 放大
trellis-view-actual-size = 實際像素（100%）
trellis-view-fit = 符合視窗
trellis-view-navigator = 導覽器
# The live view's status and figures.
trellis-live-waiting = 等待畫面
trellis-live-connecting = 正在連線…
trellis-live-playing = 正在播放
trellis-live-paused = 已暫停
trellis-live-no-signal = 無訊號
trellis-live-error = 發生錯誤
trellis-live-error-detail = 發生錯誤：{ $reason }
trellis-live-fps = { $fps } 幀/秒
trellis-live-dropped = 掉幀 { $count }
trellis-shortcuts = 快速鍵
trellis-shortcuts-hint = 點擊按鍵後按下新的按鍵即可修改（Esc 取消）。
trellis-shortcuts-reset-all = 全部恢復預設
trellis-shortcut-conflict = { $keys } 已用於「{ $action }」，請換一個按鍵。
trellis-shortcut-press = 請按下新按鍵…
trellis-shortcut-change = 修改這個快捷鍵
trellis-shortcut-reset = 恢復預設
trellis-markdown-diagram-unsupported = 只繪製 flowchart 流程圖，以下是圖的原始文字：
trellis-markdown-diagram-too-large = 流程圖過大，不予繪製，以下是圖的原始文字：
trellis-markdown-too-long = 文件過長，其餘部分不予顯示。

trellis-chart-scatter = 散佈圖
trellis-chart-line = 折線圖
trellis-chart-hist = 直方圖
trellis-chart-kde = 密度圖
trellis-chart-ecdf = 累積分布圖
trellis-chart-bar = 長條圖
trellis-chart-count = 計數圖
trellis-chart-box = 盒鬚圖
trellis-chart-violin = 小提琴圖
trellis-chart-heatmap = 熱度圖
trellis-chart-reg = 迴歸圖
trellis-chart-other = 其他
trellis-chart-count-label = 計數
trellis-chart-density = 密度
trellis-chart-probability = 機率
trellis-chart-proportion = 比例
trellis-chart-bin-start = 區間起點
trellis-chart-bin-end = 區間終點
trellis-chart-interval-low = { $interval }下限
trellis-chart-interval-high = { $interval }上限
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = 數值個數
trellis-chart-ci = { $level }% 區間
trellis-chart-sd = ± { $scale } 個標準差
trellis-chart-median = 中位數
trellis-chart-q1 = 第一四分位數
trellis-chart-q3 = 第三四分位數
trellis-chart-whisker-low = 下鬚
trellis-chart-whisker-high = 上鬚
trellis-chart-outliers = 離群值
trellis-chart-fitted = 擬合值
trellis-chart-table-view = 以表格顯示
trellis-chart-chart-view = 以圖表顯示
trellis-chart-follow-resume = 回到即時
trellis-chart-range = 顯示範圍
trellis-chart-range-value = { $low } 至 { $high }
trellis-chart-range-hint = 拖曳邊緣移動一端，拖曳中間同時移動兩端；按兩下重設。鍵盤：左右方向鍵移動範圍，按住 Shift 收窄或放寬，按住 Ctrl 步距加大；Home 重設。
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = 沒有可顯示的數值
trellis-chart-summary = { $kind }，系列數：{ $series }。{ $x }{ $y }
trellis-chart-axis-range = { $axis } 從 { $low } 到 { $high }。
trellis-chart-axis-categories = { $axis }：{ $count } 個類別。
trellis-chart-no-data = 沒有可繪製的內容：沒有可顯示的數值。
trellis-chart-error = 無法繪製此圖表：{ $reason }
trellis-chart-error-missing-column = 沒有名為「{ $column }」的欄。
trellis-chart-error-not-numeric = 欄「{ $column }」不是數值。
trellis-chart-error-not-categorical = 欄「{ $column }」不是類別。
trellis-chart-error-frame = 資料有問題（{ $detail }）。
trellis-chart-error-missing = 需要對應到 { $mapping } 的欄。
trellis-chart-error-unsupported = 不接受對應到 { $mapping } 的欄。
trellis-chart-error-too-few = 至少需要 { $needed } 個數值，目前有 { $found } 個。
trellis-chart-error-no-variance = 數值沒有變化。
trellis-chart-error-parameter = { $name } 超出範圍。
trellis-chart-error-too-many-bins = 所需的分組數超出可繪製的上限。
