"""Pilotage d'une VM de tournage (Windows ou Linux) depuis l'hôte (libvirt), sans rien y installer.

- Souris et clavier par QMP (`input-send-event`) : souris absolue (tablette USB), gestes adoucis
  pour la vidéo, frappe à vitesse humaine selon la disposition US du clavier de la VM.
- Commandes et fichiers par l'agent invité QEMU (`guest-exec`, `guest-file-*`) : en SYSTEM sous
  Windows (`cmd` ; un programme qui doit voir le bureau passe par une tâche planifiée
  "Interactive", `session`), en root sous Linux (`sh` ; `sh_x` pour la session X de l'utilisateur).
- Contrôle visuel : `virsh screenshot` (Windows), xwd dans la VM (Linux avec virgl, où
  `virsh screenshot` répond "no surface") : `capture_x`.

Bibliothèque standard seulement ; `virsh` doit pouvoir parler à qemu:///system ; `magick` sur l'hôte.
"""

import base64
import json
import math
import os
import subprocess
import tempfile
import time

VM = os.environ.get("TRESSE_VM", "windows11")
LARGEUR, HAUTEUR = 1920, 1080
CONNEXION = ["virsh", "-c", "qemu:///system"]


_VIRSH = None


def _qmp(events):
    """Une session virsh gardée ouverte : 6 ms par commande au lieu de 60 (lancement de virsh et
    connexion à chaque appel), sinon les déplacements de souris durent 4 fois trop (2026-12-15).
    virsh y répète chaque commande après son invite, puis donne la réponse JSON ou "error: ..."."""
    global _VIRSH
    if _VIRSH is None or _VIRSH.poll() is not None:
        _VIRSH = subprocess.Popen([*CONNEXION[:1], "-q", *CONNEXION[1:]], stdin=subprocess.PIPE,
                                  stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                                  bufsize=1)
    commande = json.dumps({"execute": "input-send-event", "arguments": {"events": events}})
    _VIRSH.stdin.write(f"qemu-monitor-command {VM} '{commande}'\n")
    _VIRSH.stdin.flush()
    while True:
        ligne = _VIRSH.stdout.readline()
        if not ligne:
            raise RuntimeError("virsh s'est arrêté")
        ligne = ligne.strip()
        if ligne.startswith("{"):
            if '"return"' not in ligne:
                raise RuntimeError(f"QMP a refusé la commande : {ligne}")
            return
        if ligne.startswith("error"):
            raise RuntimeError(f"virsh : {ligne}")


def _absolu(x, y):
    return [{"type": "abs", "data": {"axis": "x", "value": round(x * 32767 / (LARGEUR - 1))}},
            {"type": "abs", "data": {"axis": "y", "value": round(y * 32767 / (HAUTEUR - 1))}}]


class Souris:
    """Position connue de la souris : chaque geste part de là où le précédent s'est arrêté."""

    def __init__(self, memoire=None):
        """`memoire` : fichier où garder la position d'un lancement à l'autre (prises successives)."""
        self.memoire = memoire
        self.x, self.y = LARGEUR // 2, HAUTEUR // 2
        if memoire and os.path.exists(memoire):
            with open(memoire, encoding="ascii") as f:
                self.x, self.y = (int(v) for v in f.read().split())

    def _retenir(self):
        if self.memoire:
            with open(self.memoire, "w", encoding="ascii") as f:
                f.write(f"{self.x} {self.y}")

    def placer(self, x, y):
        _qmp(_absolu(x, y))
        self.x, self.y = x, y
        self._retenir()

    def aller(self, x, y, duree=None):
        """Déplacement adouci (courbe en S), environ 60 positions par seconde, calé sur l'horloge :
        il dure `duree` quelle que soit la latence des commandes."""
        distance = math.hypot(x - self.x, y - self.y)
        if duree is None:
            duree = min(1.1, 0.35 + distance / 2200)
        x0, y0 = self.x, self.y
        debut = time.monotonic()
        while True:
            t = min(1.0, (time.monotonic() - debut) / duree)
            s = t * t * (3 - 2 * t)
            _qmp(_absolu(round(x0 + (x - x0) * s), round(y0 + (y - y0) * s)))
            if t >= 1.0:
                break
            time.sleep(0.016)
        self.x, self.y = x, y
        self._retenir()

    def _bouton(self, nom, fois=1):
        for _ in range(fois):
            _qmp([{"type": "btn", "data": {"down": True, "button": nom}}])
            time.sleep(0.07)
            _qmp([{"type": "btn", "data": {"down": False, "button": nom}}])
            time.sleep(0.09)

    def clic(self, x, y, pause=0.25):
        self.aller(x, y)
        time.sleep(pause)
        self._bouton("left")

    def double(self, x, y):
        self.aller(x, y)
        time.sleep(0.25)
        self._bouton("left", 2)

    def droit(self, x, y):
        self.aller(x, y)
        time.sleep(0.25)
        self._bouton("right")

    def molette(self, crans):
        """Crans positifs : vers le bas."""
        nom = "wheel-down" if crans > 0 else "wheel-up"
        for _ in range(abs(crans)):
            self._bouton(nom)


def _touche(code, bas):
    return {"type": "key", "data": {"down": bas, "key": {"type": "qcode", "data": code}}}


def touches(*codes):
    """Combinaison de qcodes QEMU, ex. touches("ctrl", "v"), touches("meta_l"), touches("ret")."""
    _qmp([_touche(c, True) for c in codes])
    time.sleep(0.06)
    _qmp([_touche(c, False) for c in reversed(codes)])
    time.sleep(0.1)


# Clavier US : caractère -> (qcode, majuscule)
_US = {" ": ("spc", False), "-": ("minus", False), "_": ("minus", True), "=": ("equal", False),
       "+": ("equal", True), "/": ("slash", False), "?": ("slash", True), ".": ("dot", False),
       ",": ("comma", False), ":": ("semicolon", True), ";": ("semicolon", False),
       "\\": ("backslash", False), "|": ("backslash", True), "&": ("7", True), "%": ("5", True),
       "#": ("3", True), "'": ("apostrophe", False), '"': ("apostrophe", True), "@": ("2", True),
       "!": ("1", True), "$": ("4", True), "(": ("9", True), ")": ("0", True)}


def taper(texte, intervalle=0.07):
    for c in texte:
        if c.isascii() and c.isalpha():
            code, maj = c.lower(), c.isupper()
        elif c.isdigit():
            code, maj = c, False
        elif c in _US:
            code, maj = _US[c]
        else:
            raise ValueError(f"caractère non pris en charge : {c!r}")
        if maj:
            touches("shift", code)
        else:
            touches(code)
        time.sleep(intervalle)


def _agent(commande, arguments=None, delai=30):
    requete = {"execute": commande}
    if arguments is not None:
        requete["arguments"] = arguments
    sortie = subprocess.run([*CONNEXION, "qemu-agent-command", VM, json.dumps(requete),
                             "--timeout", str(delai)], capture_output=True, text=True, check=True)
    return json.loads(sortie.stdout)["return"]


def ecrire(chemin, contenu):
    """Écrit un fichier dans la VM (octets ou texte UTF-8)."""
    donnees = contenu.encode() if isinstance(contenu, str) else contenu
    poignee = _agent("guest-file-open", {"path": chemin, "mode": "wb"})
    for debut in range(0, len(donnees), 90 * 1024):
        morceau = base64.b64encode(donnees[debut:debut + 90 * 1024]).decode()
        _agent("guest-file-write", {"handle": poignee, "buf-b64": morceau})
    _agent("guest-file-close", {"handle": poignee})


def lire(chemin):
    """Petit fichier de la VM (journal, marque) ; une prise passe par le réseau (`curl.exe -T`)."""
    poignee = _agent("guest-file-open", {"path": chemin, "mode": "rb"})
    donnees = b""
    try:
        while True:
            bloc = _agent("guest-file-read", {"handle": poignee, "count": 256 * 1024}, delai=60)
            donnees += base64.b64decode(bloc.get("buf-b64", ""))
            if bloc.get("eof") or not bloc.get("count"):
                break
    finally:
        # Une poignée restée ouverte bloque le fichier (ffmpeg -y : "Permission denied").
        _agent("guest-file-close", {"handle": poignee})
    return donnees


def cmd(ligne, delai=120):
    """cmd.exe /c <ligne> en SYSTEM ; renvoie (code, sortie). Pour des guillemets complexes,
    écrire un .cmd avec `ecrire` et lancer ce fichier."""
    pid = _agent("guest-exec", {"path": "cmd.exe", "arg": ["/c", ligne], "capture-output": True})["pid"]
    fin = time.time() + delai
    while time.time() < fin:
        etat = _agent("guest-exec-status", {"pid": pid})
        if etat.get("exited"):
            sortie = base64.b64decode(etat.get("out-data", "")) + base64.b64decode(etat.get("err-data", ""))
            return etat.get("exitcode", 1), sortie.decode("cp850", "replace")
        time.sleep(1)
    raise TimeoutError(f"{ligne!r} : plus de {delai} s")


def session(nom, ligne_de_commande, compte):
    """Lance une commande dans la session ouverte de `compte` (PC\\utilisateur), sans mot de passe
    (tâche planifiée Interactive créée par SYSTEM). Ne l'attend pas."""
    script = (f'@echo off\r\nschtasks /create /tn "{nom}" /tr "{ligne_de_commande}" /sc once '
              f'/st 00:00 /ru {compte} /it /f >nul\r\nschtasks /run /tn "{nom}" >nul\r\n'
              f'schtasks /delete /tn "{nom}" /f >nul\r\n')
    ecrire(rf"C:\tresse-tournage\{nom}.cmd", script)
    code, sortie = cmd(rf"C:\tresse-tournage\{nom}.cmd")
    if code != 0:
        raise RuntimeError(f"tâche {nom} : {sortie}")


def capture(fichier_png, echelle=50):
    """Image de l'écran de la VM (contrôle, jamais dans la vidéo)."""
    ppm = fichier_png + ".ppm"
    subprocess.run([*CONNEXION, "screenshot", VM, ppm], check=True, capture_output=True)
    subprocess.run(["magick", ppm, "-resize", f"{echelle}%", fichier_png], check=True)
    os.remove(ppm)


def capture_brute(x, y, largeur, hauteur):
    """Zone de l'écran en octets RGB (virsh screenshot puis magick), sans fichier gardé."""
    with tempfile.TemporaryDirectory() as dossier:
        ppm = os.path.join(dossier, "ecran.ppm")
        subprocess.run([*CONNEXION, "screenshot", VM, ppm], check=True, capture_output=True)
        return subprocess.run(["magick", ppm, "-crop", f"{largeur}x{hauteur}+{x}+{y}", "+repage",
                               "-depth", "8", "rgb:-"], check=True, capture_output=True).stdout


def sh(ligne, delai=120):
    """/bin/sh -c <ligne> en root dans une VM Linux ; renvoie (code, sortie)."""
    pid = _agent("guest-exec", {"path": "/bin/sh", "arg": ["-c", ligne], "capture-output": True})["pid"]
    fin = time.time() + delai
    while time.time() < fin:
        etat = _agent("guest-exec-status", {"pid": pid})
        if etat.get("exited"):
            sortie = base64.b64decode(etat.get("out-data", "")) + base64.b64decode(etat.get("err-data", ""))
            return etat.get("exitcode", 1), sortie.decode("utf-8", "replace")
        time.sleep(0.5)
    raise TimeoutError(f"{ligne!r} : plus de {delai} s")


def sh_x(ligne, utilisateur="unsafe", uid=1000, delai=120):
    """Commande dans la session X (:0) de `utilisateur` d'une VM Linux."""
    env = (f"DISPLAY=:0 XAUTHORITY=/home/{utilisateur}/.Xauthority "
           f"DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/{uid}/bus XDG_RUNTIME_DIR=/run/user/{uid}")
    return sh(f"runuser -u {utilisateur} -- env {env} sh -c {_citer(ligne)}", delai)


def _citer(texte):
    return "'" + texte.replace("'", "'\\''") + "'"


def capture_x(fichier_png, echelle=50):
    """Image de l'écran d'une VM Linux (xwd dans la VM, conversion sur l'hôte)."""
    sh_x("xwd -root -silent > /tmp/ecran-tournage.xwd", delai=60)
    xwd = fichier_png + ".xwd"
    with open(xwd, "wb") as f:
        f.write(lire("/tmp/ecran-tournage.xwd"))
    subprocess.run(["magick", xwd, "-resize", f"{echelle}%", fichier_png], check=True)
    os.remove(xwd)
