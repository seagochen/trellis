# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = Minimizar
trellis-window-maximize = Maximizar
trellis-window-restore = Restaurar
trellis-window-close = Cerrar

trellis-hostkey-changed-title = La huella del host { $host } ha cambiado
trellis-hostkey-changed-warning = La clave que muestra ahora este host es distinta de la registrada en known_hosts. Puede que el servidor se haya reinstalado o cambiado de clave, o que alguien esté interceptando esta conexión (ataque de intermediario). No se conecte hasta saber la causa.
trellis-hostkey-recorded = Registrada ({ $key_type })
trellis-hostkey-current = Ahora ({ $key_type })
trellis-hostkey-changed-steps = Comprueba la nueva huella con el administrador del servidor. Sustituye el registro antiguo solo cuando estés seguro de que es seguro.
trellis-hostkey-replace = Sustituir la clave y conectar
trellis-hostkey-first-title = Primera conexión con { $host }
trellis-hostkey-unknown = No se puede confirmar la identidad de este host: known_hosts aún no tiene ningún registro suyo.
trellis-hostkey-fingerprint = Huella { $key_type }
trellis-hostkey-trust-hint = Si no estás seguro, comprueba esta huella con el administrador del servidor. Una vez de confianza, la clave se escribe en { $known_hosts } y ni esta aplicación ni ssh en un terminal volverán a preguntar por este host.
trellis-hostkey-trust-hint-app = Si no estás seguro, comprueba esta huella con el administrador del servidor. Una vez de confianza, la clave se escribe en { $known_hosts } y esta aplicación no volverá a preguntar por este host. Este registro es solo de la aplicación: ssh en un terminal no lo lee.
trellis-hostkey-trust = Confiar y conectar
