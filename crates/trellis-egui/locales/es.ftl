# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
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

trellis-close = Cerrar
trellis-cancel = Cancelar
trellis-ok = Aceptar
trellis-browse = Examinar…
trellis-copy = Copiar
trellis-save = Guardar
trellis-delete = Eliminar
trellis-remove = Quitar
trellis-rename = Renombrar
trellis-edit = Editar
trellis-apply = Aplicar
trellis-refresh = Actualizar
trellis-retry = Reintentar
trellis-notifications = Notificaciones
trellis-notifications-clear = Borrar todas las notificaciones
trellis-notifications-none = No hay notificaciones nuevas

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = Alejar
trellis-view-zoom-in = Acercar
trellis-view-actual-size = Píxeles reales (100 %)
trellis-view-fit = Ajustar a la ventana
trellis-view-navigator = Navegador
# The live view's status and figures.
trellis-live-waiting = Esperando fotogramas
trellis-live-connecting = Conectando…
trellis-live-playing = Reproduciendo
trellis-live-paused = En pausa
trellis-live-no-signal = Sin señal
trellis-live-error = Error
trellis-live-error-detail = Error: { $reason }
trellis-live-fps = { $fps } fps
trellis-live-dropped = { $count } descartados
trellis-shortcuts = Atajos
trellis-shortcuts-hint = Haz clic en una tecla para cambiarla y pulsa la nueva (Esc cancela).
trellis-shortcuts-reset-all = Restablecer todo
trellis-shortcut-conflict = { $keys } ya es «{ $action }»; elige otra tecla.
trellis-shortcut-press = Pulsa una tecla…
trellis-shortcut-change = Cambiar esta tecla
trellis-shortcut-reset = Restablecer
trellis-markdown-diagram-unsupported = Solo se dibujan diagramas de flujo; el texto del diagrama:
trellis-markdown-diagram-too-large = Diagrama de flujo demasiado grande para dibujarse; el texto del diagrama:
trellis-markdown-too-long = Documento demasiado largo; el resto no se muestra.

trellis-chart-scatter = Gráfico de dispersión
trellis-chart-line = Gráfico de líneas
trellis-chart-hist = Histograma
trellis-chart-kde = Gráfico de densidad
trellis-chart-ecdf = Distribución acumulada
trellis-chart-bar = Gráfico de barras
trellis-chart-count = Gráfico de recuento
trellis-chart-box = Diagrama de caja
trellis-chart-violin = Gráfico de violín
trellis-chart-heatmap = Mapa de calor
trellis-chart-reg = Gráfico de regresión
trellis-chart-other = Otros
trellis-chart-count-label = Recuento
trellis-chart-density = Densidad
trellis-chart-probability = Probabilidad
trellis-chart-proportion = Proporción
trellis-chart-bin-start = Inicio del intervalo
trellis-chart-bin-end = Fin del intervalo
trellis-chart-interval-low = { $interval }, mínimo
trellis-chart-interval-high = { $interval }, máximo
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = Valores
trellis-chart-ci = intervalo del { $level } %
trellis-chart-sd = ± { $scale } DE
trellis-chart-median = Mediana
trellis-chart-q1 = Primer cuartil
trellis-chart-q3 = Tercer cuartil
trellis-chart-whisker-low = Bigote inferior
trellis-chart-whisker-high = Bigote superior
trellis-chart-outliers = Valores atípicos
trellis-chart-fitted = Ajustado
trellis-chart-table-view = Mostrar como tabla
trellis-chart-chart-view = Mostrar como gráfico
trellis-chart-follow-resume = Volver al directo
trellis-chart-range = Rango de visualización
trellis-chart-range-value = { $low } a { $high }
trellis-chart-range-hint = Arrastra un borde para mover un extremo, la franja entre ellos para mover ambos; doble clic para restablecer. Teclas: Izquierda y Derecha mueven el rango, con Mayús lo estrechan y ensanchan, con Ctrl en pasos mayores; Inicio restablece.
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = No hay valores que mostrar
trellis-chart-summary = { $kind }, series: { $series }. { $x } { $y }
trellis-chart-axis-range = { $axis } de { $low } a { $high }.
trellis-chart-axis-categories = { $axis }: { $count } categorías.
trellis-chart-no-data = Nada que dibujar: no hay valores que mostrar.
trellis-chart-error = No se puede dibujar este gráfico: { $reason }
trellis-chart-error-missing-column = no hay ninguna columna «{ $column }».
trellis-chart-error-not-numeric = la columna «{ $column }» no contiene números.
trellis-chart-error-not-categorical = la columna «{ $column }» no contiene categorías.
trellis-chart-error-frame = los datos tienen un problema ({ $detail }).
trellis-chart-error-missing = necesita una columna asignada a { $mapping }.
trellis-chart-error-unsupported = no admite una columna asignada a { $mapping }.
trellis-chart-error-too-few = necesita al menos { $needed } valores y tiene { $found }.
trellis-chart-error-no-variance = los valores no varían.
trellis-chart-error-parameter = { $name } está fuera de rango.
trellis-chart-error-too-many-bins = necesitaría más intervalos de los que se pueden dibujar.
