# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = Minimize
trellis-window-maximize = Maximize
trellis-window-restore = Restore
trellis-window-close = Close

trellis-hostkey-changed-title = The host fingerprint of { $host } has changed
trellis-hostkey-changed-warning = The key this host shows now differs from the one recorded in known_hosts. The server may have been reinstalled or given a new key, or someone may be intercepting this connection (a man-in-the-middle attack). Do not connect until you know why.
trellis-hostkey-changed-warning-device = The key this host shows now differs from the one recorded by this app. The server may have been reinstalled or given a new key, or someone may be intercepting this connection (a man-in-the-middle attack). Do not connect until you know why.
trellis-hostkey-recorded = Recorded ({ $key_type })
trellis-hostkey-current = Now ({ $key_type })
trellis-hostkey-changed-steps = Check the new fingerprint with the server's administrator. Replace the old record only once you are sure it is safe.
trellis-hostkey-replace = Replace the key and connect
trellis-hostkey-first-title = First connection to { $host }
trellis-hostkey-unknown = This host's identity cannot be confirmed: known_hosts has no record of it yet.
trellis-hostkey-unknown-device = This host's identity cannot be confirmed: this app has no record of it yet.
trellis-hostkey-fingerprint = { $key_type } fingerprint
trellis-hostkey-trust-hint = If you are not sure, check this fingerprint with the server's administrator. Once trusted, the key is written to { $known_hosts }, and neither this app nor ssh in a terminal asks about this host again.
trellis-hostkey-trust-hint-app = If you are not sure, check this fingerprint with the server's administrator. Once trusted, the key is written to { $known_hosts } and this app does not ask about this host again. This record is the app's own: ssh in a terminal does not read it.
trellis-hostkey-trust-hint-device = If you are not sure, check this fingerprint with the server's administrator. Once trusted, the key is remembered and this app does not ask about this host again.
trellis-hostkey-trust = Trust and connect

trellis-close = Close
trellis-cancel = Cancel
trellis-ok = OK
trellis-browse = Browse…
trellis-copy = Copy
trellis-cut = Cut
trellis-paste = Paste
trellis-select-all = Select all
trellis-save = Save
trellis-delete = Delete
trellis-remove = Remove
trellis-rename = Rename
trellis-edit = Edit
trellis-apply = Apply
trellis-refresh = Refresh
trellis-retry = Retry
trellis-notifications = Notifications
trellis-notifications-clear = Clear all notifications
trellis-notifications-none = No new notifications

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = Zoom out
trellis-view-zoom-in = Zoom in
trellis-view-actual-size = Actual pixels (100%)
trellis-view-fit = Fit to window
trellis-view-navigator = Navigator
# The live view's status and figures.
trellis-live-waiting = Waiting for frames
trellis-live-connecting = Connecting…
trellis-live-playing = Playing
trellis-live-paused = Paused
trellis-live-no-signal = No signal
trellis-live-error = Error
trellis-live-error-detail = Error: { $reason }
trellis-live-fps = { $fps } fps
trellis-live-dropped = { $count } dropped
trellis-shortcuts = Shortcuts
trellis-shortcuts-hint = Click a key to change it, then press the new key (Esc cancels).
trellis-shortcuts-reset-all = Reset all
trellis-shortcut-conflict = { $keys } is already { $action }; choose another key.
trellis-shortcut-press = Press a key…
trellis-shortcut-change = Change this key
trellis-shortcut-reset = Reset
trellis-markdown-diagram-unsupported = Only flowcharts are drawn; the diagram's source:
trellis-markdown-diagram-too-large = This flowchart is too large to draw; the diagram's source:
trellis-markdown-too-long = This document is too long; the rest is not shown.

# Charts (trellis-chart): kinds, the words of tooltips and table views, the summary AccessKit
# reads, and why a chart cannot be drawn.
trellis-chart-scatter = Scatter plot
trellis-chart-line = Line chart
trellis-chart-hist = Histogram
trellis-chart-kde = Density plot
trellis-chart-ecdf = Cumulative distribution
trellis-chart-bar = Bar chart
trellis-chart-count = Count chart
trellis-chart-box = Box plot
trellis-chart-violin = Violin plot
trellis-chart-heatmap = Heatmap
trellis-chart-reg = Regression plot
trellis-chart-other = Other
trellis-chart-count-label = Count
trellis-chart-density = Density
trellis-chart-probability = Probability
trellis-chart-proportion = Proportion
trellis-chart-bin-start = Bin start
trellis-chart-bin-end = Bin end
trellis-chart-interval-low = { $interval } low
trellis-chart-interval-high = { $interval } high
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = Values
trellis-chart-ci = { $level }% interval
trellis-chart-sd = ± { $scale } SD
trellis-chart-median = Median
trellis-chart-q1 = First quartile
trellis-chart-q3 = Third quartile
trellis-chart-whisker-low = Lower whisker
trellis-chart-whisker-high = Upper whisker
trellis-chart-outliers = Outliers
trellis-chart-fitted = Fitted
trellis-chart-table-view = Show as table
trellis-chart-chart-view = Show as chart
trellis-chart-follow-resume = Back to live
trellis-chart-range = Display range
trellis-chart-range-value = { $low } to { $high }
trellis-chart-range-hint = Drag an edge to move one end, the band between them to move both; double-click to reset. Keys: Left and Right move the range, with Shift they narrow and widen it, with Ctrl in larger steps; Home resets.
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = No values to show
trellis-chart-summary = { $kind }, series: { $series }. { $x } { $y }
trellis-chart-axis-range = { $axis } from { $low } to { $high }.
trellis-chart-axis-categories = { $axis }: { $count } categories.
trellis-chart-no-data = Nothing to draw: there are no values to show.
trellis-chart-error = This chart can't be drawn: { $reason }
trellis-chart-error-missing-column = there is no column “{ $column }”.
trellis-chart-error-not-numeric = column “{ $column }” does not hold numbers.
trellis-chart-error-not-categorical = column “{ $column }” does not hold categories.
trellis-chart-error-frame = the data has a problem ({ $detail }).
trellis-chart-error-missing = it needs a column mapped to { $mapping }.
trellis-chart-error-unsupported = it takes no column mapped to { $mapping }.
trellis-chart-error-too-few = it needs at least { $needed } values and has { $found }.
trellis-chart-error-no-variance = the values do not vary.
trellis-chart-error-parameter = { $name } is out of range.
trellis-chart-error-too-many-bins = it would need more bins than can be drawn.
