# Trellis's own words for its egui parts (homology#68): the window's buttons and the host-key dialog.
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
