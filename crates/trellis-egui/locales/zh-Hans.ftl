# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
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

trellis-close = 关闭
trellis-cancel = 取消
trellis-ok = 确定
trellis-browse = 浏览…
trellis-copy = 复制
trellis-save = 保存
trellis-delete = 删除
trellis-remove = 移除
trellis-rename = 重命名
trellis-edit = 编辑
trellis-apply = 应用
trellis-refresh = 刷新
trellis-retry = 重试
trellis-notifications = 通知
trellis-notifications-clear = 清除所有通知
trellis-notifications-none = 没有新通知

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = 缩小
trellis-view-zoom-in = 放大
trellis-view-actual-size = 实际像素（100%）
trellis-view-fit = 适合窗口
trellis-view-navigator = 导航器
# The live view's status and figures.
trellis-live-waiting = 等待画面
trellis-live-connecting = 正在连接…
trellis-live-playing = 正在播放
trellis-live-paused = 已暂停
trellis-live-no-signal = 无信号
trellis-live-error = 出错
trellis-live-error-detail = 出错：{ $reason }
trellis-live-fps = { $fps } 帧/秒
trellis-live-dropped = 丢帧 { $count }
trellis-shortcuts = 快捷键
trellis-shortcuts-hint = 点击按键后按下新的按键即可修改（Esc 取消）。
trellis-shortcuts-reset-all = 全部恢复默认
trellis-shortcut-conflict = { $keys } 已用于「{ $action }」，请换一个按键。
trellis-shortcut-press = 请按下新按键…
trellis-shortcut-change = 修改这个快捷键
trellis-shortcut-reset = 恢复默认
trellis-markdown-diagram-unsupported = 只绘制 flowchart 流程图，以下是图的源文本：
trellis-markdown-diagram-too-large = 流程图过大，不予绘制，以下是图的源文本：
trellis-markdown-too-long = 文档过长，其余部分不予显示。

trellis-chart-scatter = 散点图
trellis-chart-line = 折线图
trellis-chart-hist = 直方图
trellis-chart-kde = 密度图
trellis-chart-ecdf = 累积分布图
trellis-chart-bar = 柱状图
trellis-chart-count = 计数图
trellis-chart-box = 箱线图
trellis-chart-violin = 小提琴图
trellis-chart-heatmap = 热力图
trellis-chart-reg = 回归图
trellis-chart-other = 其他
trellis-chart-count-label = 计数
trellis-chart-density = 密度
trellis-chart-probability = 概率
trellis-chart-proportion = 比例
trellis-chart-bin-start = 区间起点
trellis-chart-bin-end = 区间终点
trellis-chart-interval-low = { $interval }下限
trellis-chart-interval-high = { $interval }上限
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = 数值个数
trellis-chart-ci = { $level }% 区间
trellis-chart-sd = ± { $scale } 个标准差
trellis-chart-median = 中位数
trellis-chart-q1 = 第一四分位数
trellis-chart-q3 = 第三四分位数
trellis-chart-whisker-low = 下须
trellis-chart-whisker-high = 上须
trellis-chart-outliers = 离群值
trellis-chart-fitted = 拟合值
trellis-chart-table-view = 以表格显示
trellis-chart-chart-view = 以图表显示
trellis-chart-follow-resume = 回到实时
trellis-chart-range = 显示范围
trellis-chart-range-value = { $low } 至 { $high }
trellis-chart-range-hint = 拖动边缘移动一端，拖动中间同时移动两端；双击复位。键盘：左右方向键移动范围，按住 Shift 收窄或放宽，按住 Ctrl 步长加大；Home 复位。
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = 没有可显示的数值
trellis-chart-summary = { $kind }，系列数：{ $series }。{ $x }{ $y }
trellis-chart-axis-range = { $axis } 从 { $low } 到 { $high }。
trellis-chart-axis-categories = { $axis }：{ $count } 个类别。
trellis-chart-no-data = 没有可绘制的内容：没有可显示的数值。
trellis-chart-error = 无法绘制此图表：{ $reason }
trellis-chart-error-missing-column = 没有名为“{ $column }”的列。
trellis-chart-error-not-numeric = 列“{ $column }”不是数值。
trellis-chart-error-not-categorical = 列“{ $column }”不是类别。
trellis-chart-error-frame = 数据有问题（{ $detail }）。
trellis-chart-error-missing = 需要映射到 { $mapping } 的列。
trellis-chart-error-unsupported = 不接受映射到 { $mapping } 的列。
trellis-chart-error-too-few = 至少需要 { $needed } 个数值，现有 { $found } 个。
trellis-chart-error-no-variance = 数值没有变化。
trellis-chart-error-parameter = { $name } 超出范围。
trellis-chart-error-too-many-bins = 所需的分箱数超出可绘制的上限。
