# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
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
