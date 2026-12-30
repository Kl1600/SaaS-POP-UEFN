import { useEffect, useRef, useState } from 'react'
import { tr } from '../i18n/t'
import { Layer } from './ui'

type Demande = { message: string; repondre: (oui: boolean) => void }
let afficher: ((d: Demande) => void) | null = null

/** Demande une confirmation dans la page (#1383) : `if (!await confirmer(…)) return`. Remplace `window.confirm`, que le
 *  plugin de dialogue de Forge (Tauri) change en fonction asynchrone : sa promesse, toujours « vraie », laissait partir
 *  l'action sans réponse. `tools/confirmations.py --check` (CI) refuse `confirm(` et un `confirmer(` sans `await`. */
export const confirmer = (message: string) =>
  new Promise<boolean>(repondre => afficher ? afficher({ message, repondre }) : repondre(false))

/** Fenêtre de `confirmer`, posée une seule fois à la racine (main.tsx). Échap, le fond et « Annuler » répondent non. */
export function Confirmation() {
  const [d, setD] = useState<Demande | null>(null)
  const boite = useRef<HTMLDivElement>(null)
  const non = useRef<HTMLButtonElement>(null)
  useEffect(() => {
    // Une seconde demande annule la première : jamais de promesse sans réponse.
    afficher = n => setD(avant => { avant?.repondre(false); return n })
    return () => { afficher = null }
  }, [])
  useEffect(() => {
    if (!d) return
    const avant = document.activeElement as HTMLElement | null
    non.current?.focus()
    // En capture sur la fenêtre : Échap ne ferme pas aussi la fiche qui est dessous.
    const touche = (e: KeyboardEvent) => {
      if (e.key === 'Escape') { e.preventDefault(); e.stopImmediatePropagation(); d.repondre(false); setD(null) }
      if (e.key === 'Tab') {
        e.preventDefault(); e.stopImmediatePropagation()
        const b = Array.from(boite.current?.querySelectorAll('button') ?? [])
        b[(b.indexOf(document.activeElement as HTMLButtonElement) + 1) % b.length]?.focus()
      }
    }
    window.addEventListener('keydown', touche, true)
    return () => { window.removeEventListener('keydown', touche, true); if (avant && document.contains(avant)) avant.focus() }
  }, [d])
  if (!d) return null
  const fin = (oui: boolean) => { d.repondre(oui); setD(null) }
  return <Layer>
    <div className="scrim" style={{ zIndex: 2000 }} onClick={() => fin(false)} />
    <div ref={boite} className="modal" role="alertdialog" aria-modal="true" aria-label={tr("Confirmer")} aria-describedby="confirmation-texte"
      style={{ zIndex: 2001, width: 'min(440px,calc(100% - 32px))' }}>
      <p id="confirmation-texte" style={{ margin: 0, whiteSpace: 'pre-line', overflowWrap: 'anywhere' }}>{d.message}</p>
      <div className="row" style={{ gap: 8, justifyContent: 'flex-end', marginTop: 20 }}>
        <button ref={non} className="btn" onClick={() => fin(false)}>{tr("Annuler")}</button>
        <button className="btn pri" onClick={() => fin(true)}>{tr("Confirmer")}</button>
      </div>
    </div>
  </Layer>
}
