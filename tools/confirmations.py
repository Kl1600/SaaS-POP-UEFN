#!/usr/bin/env python3
"""Contrôle des confirmations de l'interface web (#1383).

Dans POP Forge, `window.confirm` est asynchrone (plugin de dialogue de Tauri) : `if (!confirm(…)) return` ne bloque
rien. On passe par `confirmer` (web/src/components/Confirmation.tsx), toujours attendu.

  python tools/confirmations.py --check    code 1 s'il reste un `confirm(` ou un `confirmer(` sans `await` (CI)
"""
import re
import sys
from pathlib import Path

SRC = Path(__file__).resolve().parent.parent / "web" / "src"


def fautes(texte):
    # Commentaires retirés, sans changer les numéros de ligne (« https:// » n'en est pas un).
    texte = re.sub(r"/\*.*?\*/", lambda m: "\n" * m[0].count("\n"), texte, flags=re.S)
    texte = re.sub(r"(?<!:)//.*", "", texte)
    for m in re.finditer(r"\bconfirm\s*\(|(?<!await )\bconfirmer\s*\(", texte):
        yield texte.count("\n", 0, m.start()) + 1, m[0]


def main():
    # Le contrôle se contrôle : ces cas doivent être vus, ou acceptés.
    for code, attendu in (("if (!confirm(x)) return", 1), ("window.confirm(x)", 1), ("confirmer(x) && f()", 1),
                          ("if (!await confirmer(x)) return", 0), ("// confirm(x)", 0)):
        assert len(list(fautes(code))) == attendu, code
    n = 0
    for f in sorted([*SRC.rglob("*.ts"), *SRC.rglob("*.tsx")]):
        for ligne, quoi in fautes(f.read_text(encoding="utf-8")):
            n += 1
            print(f"{f.relative_to(SRC.parent.parent).as_posix()}:{ligne} : « {quoi} » : écrire « await confirmer(…) » (#1383)")
    print(f"confirmations : {n} faute(s)" if n else "confirmations : OK")
    return 1 if n else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
