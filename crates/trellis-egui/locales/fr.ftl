# Trellis's own words for its egui parts: the window's buttons, the controls' and
# dialogs' common words, the notification centre and the host-key dialog.
# Every language has exactly English's messages (trellis_i18n::testing::same_messages).

trellis-window-minimize = Réduire
trellis-window-maximize = Agrandir
trellis-window-restore = Restaurer
trellis-window-close = Fermer

trellis-hostkey-changed-title = L’empreinte de l’hôte { $host } a changé
trellis-hostkey-changed-warning = La clé que présente maintenant cet hôte diffère de celle enregistrée dans known_hosts. Le serveur a peut-être été réinstallé ou a changé de clé, ou quelqu’un intercepte cette connexion (attaque de l’homme du milieu). Ne vous connectez pas avant d’en connaître la raison.
trellis-hostkey-recorded = Enregistrée ({ $key_type })
trellis-hostkey-current = Maintenant ({ $key_type })
trellis-hostkey-changed-steps = Vérifiez la nouvelle empreinte auprès de l’administrateur du serveur. Ne remplacez l’ancien enregistrement qu’une fois sûr que c’est sans danger.
trellis-hostkey-replace = Remplacer la clé et se connecter
trellis-hostkey-first-title = Première connexion à { $host }
trellis-hostkey-unknown = Impossible de confirmer l’identité de cet hôte : known_hosts n’en a encore aucun enregistrement.
trellis-hostkey-fingerprint = Empreinte { $key_type }
trellis-hostkey-trust-hint = En cas de doute, vérifiez cette empreinte auprès de l’administrateur du serveur. Une fois approuvée, la clé est écrite dans { $known_hosts } et ni cette application ni ssh dans un terminal ne poseront plus la question pour cet hôte.
trellis-hostkey-trust-hint-app = En cas de doute, vérifiez cette empreinte auprès de l’administrateur du serveur. Une fois approuvée, la clé est écrite dans { $known_hosts } et cette application ne posera plus la question pour cet hôte. Cet enregistrement est propre à l’application : ssh dans un terminal ne le lit pas.
trellis-hostkey-trust = Approuver et se connecter

trellis-close = Fermer
trellis-cancel = Annuler
trellis-ok = OK
trellis-browse = Parcourir…
trellis-copy = Copier
trellis-save = Enregistrer
trellis-delete = Supprimer
trellis-remove = Retirer
trellis-rename = Renommer
trellis-edit = Modifier
trellis-apply = Appliquer
trellis-refresh = Actualiser
trellis-retry = Réessayer
trellis-notifications = Notifications
trellis-notifications-clear = Effacer toutes les notifications
trellis-notifications-none = Aucune nouvelle notification

# The canvas's zoom buttons and navigator, and the shortcut table and sheet.
trellis-view-zoom-out = Zoom arrière
trellis-view-zoom-in = Zoom avant
trellis-view-actual-size = Pixels réels (100 %)
trellis-view-fit = Ajuster à la fenêtre
trellis-view-navigator = Navigateur
# The live view's status and figures.
trellis-live-waiting = En attente d’images
trellis-live-connecting = Connexion…
trellis-live-playing = Lecture
trellis-live-paused = En pause
trellis-live-no-signal = Pas de signal
trellis-live-error = Erreur
trellis-live-error-detail = Erreur : { $reason }
trellis-live-fps = { $fps } i/s
trellis-live-dropped = { $count } perdues
trellis-shortcuts = Raccourcis
trellis-shortcuts-hint = Cliquez sur un raccourci pour le changer, puis appuyez sur la nouvelle touche (Échap annule).
trellis-shortcuts-reset-all = Tout réinitialiser
trellis-shortcut-conflict = { $keys } sert déjà à « { $action } » ; choisissez une autre touche.
trellis-shortcut-press = Appuyez sur une touche…
trellis-shortcut-change = Changer ce raccourci
trellis-shortcut-reset = Réinitialiser
trellis-markdown-diagram-unsupported = Seuls les organigrammes sont dessinés ; la source du diagramme :
trellis-markdown-diagram-too-large = Organigramme trop grand pour être dessiné ; la source du diagramme :
trellis-markdown-too-long = Document trop long ; la suite n'est pas affichée.

trellis-chart-scatter = Nuage de points
trellis-chart-line = Graphique en courbes
trellis-chart-hist = Histogramme
trellis-chart-kde = Courbe de densité
trellis-chart-ecdf = Distribution cumulée
trellis-chart-bar = Graphique en barres
trellis-chart-count = Graphique de comptage
trellis-chart-box = Boîte à moustaches
trellis-chart-violin = Graphique en violon
trellis-chart-heatmap = Carte de chaleur
trellis-chart-reg = Graphique de régression
trellis-chart-other = Autres
trellis-chart-count-label = Nombre
trellis-chart-density = Densité
trellis-chart-probability = Probabilité
trellis-chart-proportion = Proportion
trellis-chart-bin-start = Début de classe
trellis-chart-bin-end = Fin de classe
trellis-chart-interval-low = { $interval }, min.
trellis-chart-interval-high = { $interval }, max.
trellis-chart-pair = { $first } · { $second }
trellis-chart-at = { $axis } { $value }
trellis-chart-n = Valeurs
trellis-chart-ci = intervalle à { $level } %
trellis-chart-sd = ± { $scale } é.-t.
trellis-chart-median = Médiane
trellis-chart-q1 = Premier quartile
trellis-chart-q3 = Troisième quartile
trellis-chart-whisker-low = Moustache inférieure
trellis-chart-whisker-high = Moustache supérieure
trellis-chart-outliers = Valeurs aberrantes
trellis-chart-fitted = Ajusté
trellis-chart-table-view = Afficher en tableau
trellis-chart-chart-view = Afficher en graphique
trellis-chart-follow-resume = Revenir au direct
trellis-chart-range = Plage d’affichage
trellis-chart-range-value = { $low } à { $high }
trellis-chart-range-hint = Faites glisser un bord pour déplacer une extrémité, la bande entre les deux pour déplacer les deux ; double-cliquez pour réinitialiser. Touches : Gauche et Droite déplacent la plage, avec Maj elles la resserrent et l’élargissent, avec Ctrl par grands pas ; Origine réinitialise.
trellis-chart-range-tip =
    { $value }
    { trellis-chart-range-hint }
trellis-chart-range-empty = Aucune valeur à afficher
trellis-chart-summary = { $kind }, séries : { $series }. { $x } { $y }
trellis-chart-axis-range = { $axis } de { $low } à { $high }.
trellis-chart-axis-categories = { $axis } : { $count } catégories.
trellis-chart-no-data = Rien à dessiner : aucune valeur à afficher.
trellis-chart-error = Impossible de dessiner ce graphique : { $reason }
trellis-chart-error-missing-column = il n’y a pas de colonne « { $column } ».
trellis-chart-error-not-numeric = la colonne « { $column } » ne contient pas de nombres.
trellis-chart-error-not-categorical = la colonne « { $column } » ne contient pas de catégories.
trellis-chart-error-frame = les données posent un problème ({ $detail }).
trellis-chart-error-missing = il faut une colonne associée à { $mapping }.
trellis-chart-error-unsupported = il n’accepte pas de colonne associée à { $mapping }.
trellis-chart-error-too-few = il faut au moins { $needed } valeurs, il y en a { $found }.
trellis-chart-error-no-variance = les valeurs ne varient pas.
trellis-chart-error-parameter = { $name } est hors limites.
trellis-chart-error-too-many-bins = il faudrait plus de classes qu’il n’est possible d’en dessiner.
