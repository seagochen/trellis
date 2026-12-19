# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = 최소화
trellis-window-maximize = 최대화
trellis-window-restore = 이전 크기로 복원
trellis-window-close = 닫기

trellis-hostkey-changed-title = { $host }의 호스트 지문이 바뀌었습니다
trellis-hostkey-changed-warning = 이 호스트가 지금 제시하는 키가 known_hosts에 기록된 키와 다릅니다. 서버를 다시 설치했거나 키를 바꿨을 수도 있고, 누군가 이 연결을 가로채고 있을 수도 있습니다(중간자 공격). 원인을 확인하기 전에는 연결하지 마세요.
trellis-hostkey-recorded = 기록됨({ $key_type })
trellis-hostkey-current = 현재({ $key_type })
trellis-hostkey-changed-steps = 새 지문을 서버 관리자에게 확인하세요. 안전하다고 확인한 경우에만 이전 기록을 바꾸세요.
trellis-hostkey-replace = 키를 바꾸고 연결
trellis-hostkey-first-title = { $host } 첫 연결
trellis-hostkey-unknown = 이 호스트의 신원을 확인할 수 없습니다. known_hosts에 아직 기록이 없습니다.
trellis-hostkey-fingerprint = { $key_type } 지문
trellis-hostkey-trust-hint = 확실하지 않으면 서버 관리자에게 이 지문을 확인하세요. 신뢰하면 이 키가 { $known_hosts }에 기록되며, 이후 이 앱과 터미널의 ssh 모두 이 호스트에 대해 다시 묻지 않습니다.
trellis-hostkey-trust-hint-app = 확실하지 않으면 서버 관리자에게 이 지문을 확인하세요. 신뢰하면 이 키가 { $known_hosts }에 기록되며, 이후 이 앱은 이 호스트에 대해 다시 묻지 않습니다. 이 기록은 앱 전용이므로 터미널의 ssh는 읽지 않습니다.
trellis-hostkey-trust = 신뢰하고 연결

trellis-close = 닫기
trellis-cancel = 취소
trellis-ok = 확인
trellis-browse = 찾아보기…
trellis-copy = 복사
trellis-save = 저장
trellis-delete = 삭제
trellis-remove = 제거
trellis-rename = 이름 바꾸기
trellis-edit = 편집
trellis-apply = 적용
trellis-refresh = 새로 고침
trellis-retry = 다시 시도
trellis-notifications = 알림
trellis-notifications-clear = 모든 알림 지우기
trellis-notifications-none = 새 알림 없음

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = 축소
trellis-view-zoom-in = 확대
trellis-view-actual-size = 실제 픽셀 (100%)
trellis-view-fit = 창에 맞추기
trellis-view-navigator = 내비게이터
# The live view's status and figures.
trellis-live-waiting = 프레임 대기 중
trellis-live-connecting = 연결 중…
trellis-live-playing = 재생 중
trellis-live-paused = 일시 정지됨
trellis-live-no-signal = 신호 없음
trellis-live-error = 오류
trellis-live-error-detail = 오류: { $reason }
trellis-live-fps = { $fps } fps
trellis-live-dropped = 드롭 { $count }
trellis-shortcuts = 단축키
trellis-shortcuts-hint = 키를 클릭한 뒤 새 키를 누르세요(Esc로 취소).
trellis-shortcuts-reset-all = 모두 기본값으로
trellis-shortcut-conflict = { $keys }는 이미 「{ $action }」에 쓰이고 있습니다. 다른 키를 선택하세요.
trellis-shortcut-press = 키를 누르세요…
trellis-shortcut-change = 이 키 변경
trellis-shortcut-reset = 기본값으로
trellis-markdown-diagram-unsupported = flowchart만 그립니다. 다이어그램의 원문:
trellis-markdown-diagram-too-large = flowchart가 너무 커서 그리지 않습니다. 다이어그램의 원문:
trellis-markdown-too-long = 문서가 너무 길어 나머지는 표시하지 않습니다.

trellis-chart-scatter = 산점도
trellis-chart-line = 선 그래프
trellis-chart-hist = 히스토그램
trellis-chart-kde = 밀도 그래프
trellis-chart-ecdf = 누적 분포
trellis-chart-bar = 막대 그래프
trellis-chart-count = 개수 그래프
trellis-chart-box = 상자 그림
trellis-chart-violin = 바이올린 그림
trellis-chart-heatmap = 히트맵
trellis-chart-reg = 회귀 그래프
trellis-chart-other = 기타
trellis-chart-count-label = 개수
trellis-chart-density = 밀도
trellis-chart-probability = 확률
trellis-chart-proportion = 비율
trellis-chart-bin-start = 구간 시작
trellis-chart-bin-end = 구간 끝
trellis-chart-interval-low = { $interval } 하한
trellis-chart-interval-high = { $interval } 상한
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = 값 개수
trellis-chart-ci = { $level }% 구간
trellis-chart-sd = ± { $scale } 표준편차
trellis-chart-median = 중앙값
trellis-chart-q1 = 제1사분위수
trellis-chart-q3 = 제3사분위수
trellis-chart-whisker-low = 아래 수염
trellis-chart-whisker-high = 위 수염
trellis-chart-outliers = 이상값
trellis-chart-fitted = 적합값
trellis-chart-table-view = 표로 보기
trellis-chart-chart-view = 그래프로 보기
trellis-chart-follow-resume = 실시간으로 돌아가기
trellis-chart-range = 표시 범위
trellis-chart-range-value = { $low } ~ { $high }
trellis-chart-range-hint = 가장자리를 끌면 한쪽 끝이, 사이의 띠를 끌면 양쪽이 움직입니다. 두 번 클릭하면 초기화됩니다. 키: 왼쪽/오른쪽은 범위 이동, Shift와 함께 좁히기/넓히기, Ctrl과 함께 큰 단위 이동, Home은 초기화.
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = 표시할 값이 없습니다
trellis-chart-summary = { $kind }, 계열 수: { $series }. { $x } { $y }
trellis-chart-axis-range = { $axis }: { $low }에서 { $high }까지.
trellis-chart-axis-categories = { $axis }: 범주 { $count }개.
trellis-chart-no-data = 그릴 것이 없습니다. 표시할 값이 없습니다.
trellis-chart-error = 이 그래프를 그릴 수 없습니다. { $reason }
trellis-chart-error-missing-column = “{ $column }” 열이 없습니다.
trellis-chart-error-not-numeric = “{ $column }” 열은 숫자가 아닙니다.
trellis-chart-error-not-categorical = “{ $column }” 열은 범주가 아닙니다.
trellis-chart-error-frame = 데이터에 문제가 있습니다({ $detail }).
trellis-chart-error-missing = { $mapping }에 연결할 열이 필요합니다.
trellis-chart-error-unsupported = { $mapping }에 연결한 열은 받지 않습니다.
trellis-chart-error-too-few = 값이 { $needed }개 이상 필요하지만 { $found }개입니다.
trellis-chart-error-no-variance = 값에 변화가 없습니다.
trellis-chart-error-parameter = { $name } 값이 범위를 벗어났습니다.
trellis-chart-error-too-many-bins = 그릴 수 있는 것보다 많은 구간이 필요합니다.
