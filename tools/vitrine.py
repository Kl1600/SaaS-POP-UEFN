#!/usr/bin/env python3
"""Refait les captures de la vitrine (web/public/vitrine/{fr,en}-*.webp) sur l'interface simple de POP Forge (#1357).

Une commande :  python tools/vitrine.py   (depuis la racine du dépôt, après `npm run build` dans web/)

Ce que fait le script :
1. lance le vrai serveur POP (server/target/release ou debug/pop-server, ou --serveur) sur un port libre, avec une base
   neuve dans un dossier temporaire et le compte de test (POP_DEV_ACCOUNT=1, identifiant kl / kl) ;
2. crée, par les vraies routes, une map par langue : date de sortie, jalons, tâches, puis une IA (clé MCP) qui appelle
   POP par /mcp comme le ferait Claude Code (réserve une tâche, note sa progression, écrit, pose une question), et un
   message de l'humain à cet agent ;
3. ouvre /forge dans Chromium (Playwright) en mode simple, thème sombre, avec un faux pont Tauri (FAUX_FORGE plus bas) :
   le navigateur n'est pas POP Forge, ce pont répond aux commandes de Forge comme un Forge sans UEFN ouvert ;
4. capture les quatre écrans (2000 × 1222, webp) : Studio en direct, Ma map, une tâche avec son IA, Connecte ton IA.

Rien n'est codé en dur dans la page : tout ce qu'on voit vient du serveur. Options : --sortie DOSSIER, --serveur BINAIRE,
--langues fr,en, --clair (thème clair).
Il faut Playwright : pip install playwright && python -m playwright install chromium ; et Pillow pour le webp.
"""
import argparse
import datetime as dt
import http.cookiejar
import io
import json
import os
import shutil
import socket
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
from pathlib import Path

RACINE = Path(__file__).resolve().parent.parent
LARGEUR, HAUTEUR = 2000, 1222
# Fenêtre de 1250 × 764 px en CSS (un écran de PC), rendue à l'échelle 1,6 : l'image fait 2000 × 1222.
ECHELLE = 1.6
VUE = {"width": round(LARGEUR / ECHELLE), "height": round(HAUTEUR / ECHELLE)}
# Masqué sur les images : les notifications passagères, et le bandeau d'état de la map (#300), qui dit seulement que la
# machine de capture n'a ni relais ni UEFN (le badge « UEFN fermé » de la barre le montre déjà).
MASQUE = ".toast, [aria-label='État de Forge'], [aria-label='Forge status'] { display: none !important; }"

# Faux pont Tauri : la page /forge ne s'affiche que dans POP Forge (window.__TAURI__). Il répond comme un Forge
# installé, sans UEFN ouvert, sans agent lancé dans Forge : les agents montrés sont des IA connectées par MCP.
FAUX_FORGE = """
(() => {
  const reponses = {
    etat_relais: 'UEFN fermé', liaison: null, etat_lancement: 'libre', projet_ouvert: null,
    forge_version: %(version)s, direct_actifs: [], direct_interrompus: [], jeton_lire: 'vitrine',
    outils_ia: [{ id: 'claude_code', lancable: true }, { id: 'codex', lancable: true }],
  }
  const invoke = async (cmd) => (cmd in reponses ? reponses[cmd] : null)
  window.__TAURI__ = { core: { invoke } }
})()
"""

# Contenu des maps créées pour les captures, par langue. Les dates sont relatives au jour de la capture.
DONNEES = {
    "fr": {
        "map": "Course des toits",
        "jalons": [(-6, "Blockout jouable"), (9, "Premier playtest à 4"), (24, "Bêta fermée")],
        "sortie": 38,
        # (titre, statut, dépendances par indice)
        "taches": [
            ("Brief et règles du mode", "done", []),
            ("Blockout de la zone de départ", "done", []),
            ("Score par élimination en Verse", "todo", []),
            ("Boutique d'améliorations entre les manches", "todo", [2]),
            ("Pièges du toit nord", "blocked", []),
            ("Miniature et titre de la map", "todo", []),
            ("Playtest à 4 joueurs", "todo", [2, 3]),
        ],
        "tache_ia": 3,
        "agent": "Claude Code",
        "humain": "Prends la tâche du score : +1 point par élimination, affiché en haut de l'écran.",
        "progres": ("Règles du studio lues ; plan : un score_manager.verse qui écoute les éliminations.",
                    "Écrire le Verse, compiler, tester avec 2 joueurs."),
        "message": "Je prends #3. Je pars sur un score_manager.verse branché sur l'élimination de chaque joueur ; "
                   "le score s'affiche en haut de l'écran.",
        "question": "Le score repart-il à zéro à chaque manche ?",
        "choix": ["Oui, à chaque manche", "Non, il se cumule sur la partie"],
    },
    "en": {
        "map": "Rooftop Rush",
        "jalons": [(-6, "Playable blockout"), (9, "First 4-player playtest"), (24, "Closed beta")],
        "sortie": 38,
        "taches": [
            ("Game mode brief and rules", "done", []),
            ("Spawn area blockout", "done", []),
            ("Score per elimination in Verse", "todo", []),
            ("Upgrade shop between rounds", "todo", [2]),
            ("North roof traps", "blocked", []),
            ("Map thumbnail and title", "todo", []),
            ("4-player playtest", "todo", [2, 3]),
        ],
        "tache_ia": 3,
        "agent": "Claude Code",
        "humain": "Take the score task: +1 point per elimination, shown at the top of the screen.",
        "progres": ("Studio rules read; plan: a score_manager.verse that listens to eliminations.",
                    "Write the Verse, compile, test with 2 players."),
        "message": "Taking #3. I'm going with a score_manager.verse hooked to each player's elimination; "
                   "the score shows at the top of the screen.",
        "question": "Does the score reset every round?",
        "choix": ["Yes, every round", "No, it adds up over the match"],
    },
}


class Pop:
    """Client HTTP minimal du serveur POP : session par cookie, en-tête anti-CSRF x-pop: 1."""

    def __init__(self, base: str):
        self.base = base
        self.jar = http.cookiejar.CookieJar()
        self.op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar))

    def req(self, methode: str, chemin: str, corps=None, jeton: str | None = None):
        data = None if corps is None else json.dumps(corps).encode()
        r = urllib.request.Request(self.base + chemin, data=data, method=methode)
        r.add_header("content-type", "application/json")
        r.add_header("x-pop", "1")
        if jeton:
            r.add_header("authorization", "Bearer " + jeton)
        try:
            with self.op.open(r, timeout=30) as rep:
                txt = rep.read().decode() or "null"
        except urllib.error.HTTPError as e:
            raise SystemExit(f"{methode} {chemin} : {e.code} {e.read().decode()[:300]}")
        return json.loads(txt)

    def mcp(self, jeton: str, outil: str, args: dict):
        rep = self.req("POST", "/mcp", {"jsonrpc": "2.0", "id": 1, "method": "tools/call",
                                        "params": {"name": outil, "arguments": args}}, jeton)
        res = rep.get("result") or {}
        if "error" in rep or res.get("isError"):
            raise SystemExit(f"appel MCP {outil} refusé : {json.dumps(rep, ensure_ascii=False)[:400]}")
        return res


def port_libre() -> int:
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


def binaire(choisi: str | None) -> Path:
    if choisi:
        return Path(choisi)
    for p in ("server/target/release/pop-server", "server/target/debug/pop-server"):
        for f in (RACINE / p, RACINE / (p + ".exe")):
            if f.exists():
                return f
    raise SystemExit("pop-server introuvable : compilez server/ (cargo build) ou donnez --serveur.")


def remplir(pop: Pop, sid: int, d: dict) -> int:
    """Crée la map de `d` par les vraies routes et rend son id."""
    jour = dt.date.today()
    date = lambda n: (jour + dt.timedelta(days=n)).isoformat()
    mid = pop.req("POST", f"/api/studios/{sid}/maps", {"name": d["map"], "release_date": date(d["sortie"])})["map_id"]
    for n, titre in d["jalons"]:
        pop.req("POST", f"/api/maps/{mid}/milestones", {"title": titre, "date": date(n)})
    ids, nums = [], []
    for titre, statut, deps in d["taches"]:
        # Les dépendances se donnent par numéro de tâche.
        t = pop.req("POST", f"/api/maps/{mid}/tasks", {"title": titre, "deps": [nums[i] for i in deps]})
        ids.append(t["id"]); nums.append(t["number"])
    # Statuts posés après coup, comme dans l'interface (une tâche se crée « à faire »).
    for (_, statut, _), tid in zip(d["taches"], ids):
        if statut != "todo":
            pop.req("POST", f"/api/tasks/{tid}/status", {"status": statut})
    return mid


def faire_travailler(pop: Pop, mid: int, d: dict):
    """L'IA : une clé MCP de la map, utilisée par /mcp comme le ferait Claude Code."""
    cle = pop.req("POST", "/api/me/tokens", {"name": d["agent"], "kind": "claude_code", "scope": "write", "map": mid})
    jeton, agent = cle["token"], cle["id"]
    n = d["tache_ia"]
    pop.mcp(jeton, "list_tasks", {})
    pop.req("POST", f"/api/maps/{mid}/agents/{agent}/messages", {"body": d["humain"]})
    pop.mcp(jeton, "claim_task", {"number": n})
    pop.mcp(jeton, "set_task_status", {"number": n, "status": "doing"})
    pop.mcp(jeton, "send_message", {"body": d["message"]})
    pop.mcp(jeton, "save_progress", {"done": d["progres"][0], "todo": d["progres"][1]})
    pop.mcp(jeton, "ask_user", {"question": d["question"], "choices": d["choix"]})


def capturer(base: str, langue: str, mid: int, d: dict, ecrans: list[str], sortie: Path, clair: bool, version: str):
    from playwright.sync_api import sync_playwright
    from PIL import Image

    def enregistrer(png: bytes, nom: str):
        img = Image.open(io.BytesIO(png)).convert("RGB")
        if img.size != (LARGEUR, HAUTEUR):
            img = img.resize((LARGEUR, HAUTEUR), Image.LANCZOS)
        f = sortie / f"{langue}-{nom}.webp"
        img.save(f, "WEBP", quality=82, method=6)
        print(f"  {f.relative_to(RACINE) if f.is_relative_to(RACINE) else f} ({f.stat().st_size // 1024} Ko)")

    with sync_playwright() as p:
        nav = p.chromium.launch()
        ctx = nav.new_context(viewport=VUE, device_scale_factor=ECHELLE, locale="fr-FR" if langue == "fr" else "en-GB")
        ctx.add_init_script(FAUX_FORGE % {"version": json.dumps(version)})
        ctx.add_init_script(f"""try {{ localStorage.setItem('pop-lang', '{langue}'); localStorage.setItem('pop.dark', '{0 if clair else 1}');
          localStorage.setItem('pop.map', '{mid}') }} catch {{}}""")
        page = ctx.new_page()
        page.on("pageerror", lambda e: print("  erreur de la page :", e))
        # Connexion par la vraie route ; le cookie de session sert ensuite à la page.
        page.goto(base + "/connexion")
        r = page.request.post(base + "/api/auth/login", data={"login": "kl", "password": "kl"}, headers={"x-pop": "1"})
        if not r.ok:
            raise SystemExit(f"connexion refusée : {r.status} {r.text()[:200]}")
        page.request.put(base + "/api/me/current-map", data={"map_id": mid}, headers={"x-pop": "1"})

        def ouvrir():
            page.goto(base + "/forge")
            page.wait_for_selector(".forge-simple-barre", timeout=20000)
            page.add_style_tag(content=MASQUE)

        def calme():
            page.wait_for_load_state("networkidle")
            page.wait_for_timeout(1500)

        def onglet(nom: str):
            page.get_by_role("tab", name=nom, exact=True).first.click()

        studio, mamap = ("Studio", "Ma map") if langue == "fr" else ("Studio", "My map")
        ouvrir()
        for e in ecrans:
            if e == "ia":
                # Connecte ton IA : ce que voit un compte dont aucune IA n'a encore appelé POP.
                page.wait_for_selector(".forge-contenu h1, .forge-contenu h2", timeout=20000)
            elif e == "studio":
                # Studio en direct : l'écran d'ouverture du mode simple, avec « Démarrer un agent ».
                onglet(studio)
            elif e == "mamap":
                # Ma map : date de sortie, jalons, tâches à faire.
                onglet(mamap)
            elif e == "tache":
                # Une tâche : l'IA qui y travaille (discussion, question, problème).
                onglet(mamap); calme()
                page.locator(".forge-mamap-tache").filter(has_text=f"#{d['tache_ia']} ").first.click()
            calme()
            enregistrer(page.screenshot(), e)
        nav.close()


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--sortie", default=str(RACINE / "web/public/vitrine"))
    ap.add_argument("--serveur")
    ap.add_argument("--langues", default="fr,en")
    ap.add_argument("--clair", action="store_true")
    a = ap.parse_args()
    dist = RACINE / "web/dist/index.html"
    if not dist.exists():
        raise SystemExit("web/dist absent : lancez `npm run build` dans web/.")
    version = json.loads((RACINE / "forge/tauri.conf.json").read_text(encoding="utf-8"))["version"]
    sortie = Path(a.sortie); sortie.mkdir(parents=True, exist_ok=True)
    tmp = Path(tempfile.mkdtemp(prefix="vitrine-"))
    port = port_libre()
    env = dict(os.environ, PORT=str(port), POP_DEV_ACCOUNT="1", POP_WEB_DIR=str(RACINE / "web/dist"),
               DATABASE_URL=f"sqlite://{tmp / 'vitrine.db'}?mode=rwc")
    srv = subprocess.Popen([str(binaire(a.serveur))], env=env, cwd=tmp, stdout=open(tmp / "serveur.log", "w"), stderr=subprocess.STDOUT)
    base = f"http://127.0.0.1:{port}"
    try:
        for _ in range(120):
            try:
                urllib.request.urlopen(base + "/", timeout=1); break
            except Exception:
                if srv.poll() is not None:
                    raise SystemExit("le serveur s'est arrêté : voir " + str(tmp / "serveur.log"))
                time.sleep(0.5)
        langues = a.langues.split(",")
        pop = Pop(base)
        pop.req("POST", "/api/auth/login", {"login": "kl", "password": "kl"})
        # Mode simple (choix gardé sur le compte), sans l'écran « Ouvrir une map » au lancement.
        pop.req("PUT", "/api/me/ui-prefs", {"forge_simple": True, "forge_ouverture": False})
        sid = pop.req("GET", "/api/me")["studios"][0]["id"]
        maps = {l: remplir(pop, sid, DONNEES[l]) for l in langues}
        # « Connecte ton IA » d'abord : tant qu'aucune IA du compte n'a appelé POP, Forge simple ne montre que cet écran.
        for l in langues:
            print(f"{l} : map « {DONNEES[l]['map']} » (id {maps[l]})")
            capturer(base, l, maps[l], DONNEES[l], ["ia"], sortie, a.clair, version)
        for l in langues:
            faire_travailler(pop, maps[l], DONNEES[l])
        for l in langues:
            capturer(base, l, maps[l], DONNEES[l], ["studio", "mamap", "tache"], sortie, a.clair, version)
    finally:
        srv.terminate(); srv.wait(10)
        shutil.rmtree(tmp, ignore_errors=True)


if __name__ == "__main__":
    sys.exit(main())
