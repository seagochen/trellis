# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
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

trellis-close = Fechar
trellis-cancel = Cancelar
trellis-ok = OK
trellis-browse = Procurar…
trellis-copy = Copiar
trellis-save = Salvar
trellis-delete = Excluir
trellis-remove = Remover
trellis-rename = Renomear
trellis-edit = Editar
trellis-apply = Aplicar
trellis-refresh = Atualizar
trellis-retry = Tentar novamente
trellis-notifications = Notificações
trellis-notifications-clear = Limpar todas as notificações
trellis-notifications-none = Nenhuma notificação nova

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = Diminuir zoom
trellis-view-zoom-in = Aumentar zoom
trellis-view-actual-size = Pixels reais (100%)
trellis-view-fit = Ajustar à janela
trellis-view-navigator = Navegador
# The live view's status and figures.
trellis-live-waiting = Aguardando quadros
trellis-live-connecting = Conectando…
trellis-live-playing = Reproduzindo
trellis-live-paused = Pausado
trellis-live-no-signal = Sem sinal
trellis-live-error = Erro
trellis-live-error-detail = Erro: { $reason }
trellis-live-fps = { $fps } qps
trellis-live-dropped = { $count } descartados
trellis-shortcuts = Atalhos
trellis-shortcuts-hint = Clique em um atalho para alterá-lo e pressione a nova tecla (Esc cancela).
trellis-shortcuts-reset-all = Restaurar tudo
trellis-shortcut-conflict = { $keys } já é «{ $action }»; escolha outra tecla.
trellis-shortcut-press = Pressione uma tecla…
trellis-shortcut-change = Alterar esta tecla
trellis-shortcut-reset = Restaurar
trellis-markdown-diagram-unsupported = Só fluxogramas são desenhados; o texto do diagrama:
trellis-markdown-diagram-too-large = Fluxograma grande demais para ser desenhado; o texto do diagrama:
trellis-markdown-too-long = Documento longo demais; o restante não é exibido.

trellis-chart-scatter = Gráfico de dispersão
trellis-chart-line = Gráfico de linhas
trellis-chart-hist = Histograma
trellis-chart-kde = Gráfico de densidade
trellis-chart-ecdf = Distribuição acumulada
trellis-chart-bar = Gráfico de barras
trellis-chart-count = Gráfico de contagem
trellis-chart-box = Diagrama de caixa
trellis-chart-violin = Gráfico de violino
trellis-chart-heatmap = Mapa de calor
trellis-chart-reg = Gráfico de regressão
trellis-chart-other = Outros
trellis-chart-count-label = Contagem
trellis-chart-density = Densidade
trellis-chart-probability = Probabilidade
trellis-chart-proportion = Proporção
trellis-chart-bin-start = Início do intervalo
trellis-chart-bin-end = Fim do intervalo
trellis-chart-interval-low = { $interval }, mínimo
trellis-chart-interval-high = { $interval }, máximo
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = Valores
trellis-chart-ci = intervalo de { $level }%
trellis-chart-sd = ± { $scale } DP
trellis-chart-median = Mediana
trellis-chart-q1 = Primeiro quartil
trellis-chart-q3 = Terceiro quartil
trellis-chart-whisker-low = Bigode inferior
trellis-chart-whisker-high = Bigode superior
trellis-chart-outliers = Valores atípicos
trellis-chart-fitted = Ajustado
trellis-chart-table-view = Mostrar como tabela
trellis-chart-chart-view = Mostrar como gráfico
trellis-chart-follow-resume = Voltar ao vivo
trellis-chart-range = Intervalo de exibição
trellis-chart-range-value = { $low } a { $high }
trellis-chart-range-hint = Arraste uma borda para mover uma ponta, a faixa entre elas para mover as duas; clique duas vezes para redefinir. Teclas: Esquerda e Direita movem o intervalo, com Shift o estreitam e alargam, com Ctrl em passos maiores; Home redefine.
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = Nenhum valor para mostrar
trellis-chart-summary = { $kind }, séries: { $series }. { $x } { $y }
trellis-chart-axis-range = { $axis } de { $low } a { $high }.
trellis-chart-axis-categories = { $axis }: { $count } categorias.
trellis-chart-no-data = Nada para desenhar: não há valores para mostrar.
trellis-chart-error = Não é possível desenhar este gráfico: { $reason }
trellis-chart-error-missing-column = não há coluna “{ $column }”.
trellis-chart-error-not-numeric = a coluna “{ $column }” não contém números.
trellis-chart-error-not-categorical = a coluna “{ $column }” não contém categorias.
trellis-chart-error-frame = os dados têm um problema ({ $detail }).
trellis-chart-error-missing = é preciso uma coluna mapeada para { $mapping }.
trellis-chart-error-unsupported = não aceita coluna mapeada para { $mapping }.
trellis-chart-error-too-few = são precisos pelo menos { $needed } valores e há { $found }.
trellis-chart-error-no-variance = os valores não variam.
trellis-chart-error-parameter = { $name } está fora do intervalo.
trellis-chart-error-too-many-bins = seriam precisos mais intervalos do que é possível desenhar.
