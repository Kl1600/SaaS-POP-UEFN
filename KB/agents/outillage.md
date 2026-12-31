# Domaine outillage

Entrées sur le modèle de `KB/README.md`, la plus récente en haut. Seul l'agent de ce domaine écrit ici.

```
FAIT | #253 CI et déploiement : vérification complète, base saine | 23/11 20:20
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : base = d0ebd9c ; CI 45255357594 vert (7 jobs) ; déployer 45256109076 vert (4 jobs, Discord 204)
Reste : rien ; RUNNER absente (dépôt public, minutes gratuites) ; cache sous 10 Go
Bloque : rien
```

```
EN REVUE | #185 Discord : messages automatiques pour les issues et les déploiements | 22/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : tools/discord.py (webhooks, notes de version depuis git), action « discord : issues »,
       job « notes de version et Discord » dans « déployer » (release deploy-AAAA-MM-JJ-<sha>), deploy/README.md §4.2
Reste : secrets DISCORD_WEBHOOK_ISSUES et DISCORD_WEBHOOK_DEPLOIEMENTS (propriétaire du dépôt), essai réel
Bloque : rien
Piège : sans User-Agent explicite, Discord refuse parfois urllib ; ne jamais afficher l'URL d'un webhook dans un journal
```

```
FAIT | #618 Déploiement : installer à chaque version les fichiers de deploy/, sans toucher au .env | 28/11
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : Dockerfile copie docker-compose.yml, Caddyfile, litestream.yml, deployer.sh dans /app/deploy ; deployer.sh les extrait (docker create + cp), remplace ceux qui ont changé (ancien en .avant-deploiement), pose deployer.sh.nouveau, liste par nom les variables sans valeur dans le .env. Testé avec docker simulé (3 cas)
Reste : copier une fois le nouveau deployer.sh sur le serveur (scp), sinon l'ancien script ne synchronise rien
```

```
FAIT | #1204 Forge hybride · Étude : quoi tourne dans Forge, quoi reste au VPS, et comment synchroniser | 10/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : KB/ARCHI-FORGE-LOCAL.md : pop-server en bibliothèque dans Forge, 98 outils classés, synchro uid/version/sync_log, 12 tâches
Reste : chantier en issues #1205-#1209 et #1212-#1218 (prenables : #1205, #1212)
Bloque : rien
```

```
FAIT | #1286 Forge hybride · Étude : l'interface dans Forge (routes, session locale, direct) | 12/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : KB/ARCHI-FORGE-INTERFACE.md : LOCAL servi en local, VPS/MIXTE relayés par le serveur local (session VPS tenue par Forge), session locale, hub partagé, 5 tâches
Reste : #1289, #1290, #1291 (serveur), #1292 (relais), puis #1207
Bloque : rien
```

```
FAIT | #1317 Outillage · « relais Windows » et la règle de version couvrent le serveur embarqué | 15/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : relais-windows.yml se déclenche aussi sur server/src, migrations, skills, data, assets, Cargo.toml/lock (tous compilés dans Forge) ; ci.yml : relais_src et règle de version idem ; AGENTS.md §5
Reste : rien
Piège : depuis #1317, toute branche qui touche ces dossiers de server/ demande une nouvelle version de Forge, une entrée dans forge/NOUVEAUTES.md et le commit du workflow « relais Windows »
```

```
FAIT | #1390 CI : accélérer l'installateur de Forge | 31/12
Owner : benybens | Sur la tâche : Claude Code, pour benybens
Fait : « relais Windows » remplit son cache sur main (fusion, lundi et jeudi) et les branches le lisent sans enregistrer le leur ; rien à compiler si la branche ne change pas Forge ; le CI de main garde les tests de Forge mais ne refait pas l'installateur fourni par la branche ; installateur en 7 min au lieu de 15 (runs 52986709029 et 52854770650)
Reste : rien
Piège : un cache créé par une branche n'est jamais lu par une autre, seul celui de main l'est ; clé commune `shared-key: forge-release`
```
