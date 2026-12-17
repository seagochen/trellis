# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = Minimizar
trellis-window-maximize = Maximizar
trellis-window-restore = Restaurar
trellis-window-close = Fechar

trellis-hostkey-changed-title = A impressão digital do host { $host } mudou
trellis-hostkey-changed-warning = A chave que este host apresenta agora é diferente da registrada em known_hosts. O servidor pode ter sido reinstalado ou trocado de chave, ou alguém pode estar interceptando esta conexão (ataque man-in-the-middle). Não conecte antes de saber o motivo.
trellis-hostkey-recorded = Registrada ({ $key_type })
trellis-hostkey-current = Agora ({ $key_type })
trellis-hostkey-changed-steps = Confira a nova impressão digital com o administrador do servidor. Substitua o registro antigo só quando tiver certeza de que é seguro.
trellis-hostkey-replace = Substituir a chave e conectar
trellis-hostkey-first-title = Primeira conexão com { $host }
trellis-hostkey-unknown = Não é possível confirmar a identidade deste host: known_hosts ainda não tem registro dele.
trellis-hostkey-fingerprint = Impressão digital { $key_type }
trellis-hostkey-trust-hint = Se não tiver certeza, confirme esta impressão digital com o administrador do servidor. Depois de confiar, a chave é gravada em { $known_hosts } e nem este aplicativo nem o ssh no terminal perguntarão de novo sobre este host.
trellis-hostkey-trust-hint-app = Se não tiver certeza, confirme esta impressão digital com o administrador do servidor. Depois de confiar, a chave é gravada em { $known_hosts } e este aplicativo não perguntará de novo sobre este host. Este registro é só do aplicativo: o ssh no terminal não o lê.
trellis-hostkey-trust = Confiar e conectar
