// Site sur téléphone (#1233) : menu burger de la vitrine et bouton « POP Forge » qui ne promet pas une installation
// impossible sur un téléphone (Forge s'installe sur un PC Windows : on propose de s'envoyer le lien ou de le copier).
import { useEffect, useId, useRef, useState } from 'react'
import { Copy, Menu, Send, X } from '../icons'
import { tr } from '../i18n/t'

/** Téléphone ou tablette (iPhone, iPad, Android…), d'après le navigateur : là, POP Forge ne s'installe pas. */
export function estMobile(): boolean {
  if (typeof navigator === 'undefined') return false
  const ua = navigator.userAgent || ''
  if (/Android|iPhone|iPad|iPod|Mobile|Silk|Kindle|BlackBerry|Opera Mini|IEMobile/i.test(ua)) return true
  // iPadOS se présente comme un Mac : on le reconnaît à l'écran tactile.
  return /Macintosh/.test(ua) && (navigator.maxTouchPoints ?? 0) > 1
}

export type LienMenu = { label: string; href: string; onClick?: () => void; actif?: boolean; bouton?: boolean }

/** Bouton burger (visible sous 768 px, voir landing.css) et son menu : se ferme au clic sur un lien, au clic dehors et
 *  à Échap (le focus revient au bouton) ; au clavier, le premier lien prend le focus à l'ouverture. */
export function MenuMobile({ liens }: { liens: LienMenu[] }) {
  const [open, setOpen] = useState(false)
  const id = useId()
  const btn = useRef<HTMLButtonElement>(null)
  const panneau = useRef<HTMLDivElement>(null)
  useEffect(() => {
    if (!open) return
    panneau.current?.querySelector<HTMLElement>('a')?.focus()
    const key = (e: KeyboardEvent) => { if (e.key === 'Escape') { setOpen(false); btn.current?.focus() } }
    const down = (e: PointerEvent) => {
      const c = e.target as Node
      if (!panneau.current?.contains(c) && !btn.current?.contains(c)) setOpen(false)
    }
    // Plus large que 768 px (téléphone tourné, fenêtre agrandie) : le menu n'a plus lieu d'être.
    const mq = window.matchMedia('(min-width: 769px)')
    const large = () => { if (mq.matches) setOpen(false) }
    document.addEventListener('keydown', key); document.addEventListener('pointerdown', down); mq.addEventListener('change', large)
    return () => { document.removeEventListener('keydown', key); document.removeEventListener('pointerdown', down); mq.removeEventListener('change', large) }
  }, [open])
  return <>
    <button ref={btn} type="button" className="vburger" aria-expanded={open} aria-controls={id}
      aria-label={open ? tr("Fermer le menu") : tr("Ouvrir le menu")} onClick={() => setOpen(o => !o)}>
      {open ? <X size={22} /> : <Menu size={22} />}
    </button>
    {open && <div className="vmobile" id={id} ref={panneau}>
      <nav aria-label={tr("Menu du site")}>
        {liens.map(l => <a key={l.label} href={l.href} className={l.bouton ? 'bouton' : undefined} aria-current={l.actif ? 'page' : undefined}
          onClick={e => { if (l.onClick) { e.preventDefault(); l.onClick() } setOpen(false) }}>{l.label}</a>)}
      </nav>
    </div>}
  </>
}

/** À la place du bouton d'installation sur un téléphone : Forge s'installe sur un PC Windows, on s'envoie le lien
 *  (partage du téléphone, sinon e-mail à soi-même) ou on le copie. */
export function LienPourPC({ lien }: { lien: string }) {
  const [copie, setCopie] = useState(false)
  const envoyer = async () => {
    const titre = tr("POP Forge, à installer sur votre PC Windows")
    if (navigator.share) { try { await navigator.share({ title: titre, url: lien }); return } catch { /* partage annulé */ } }
    location.href = `mailto:?subject=${encodeURIComponent(titre)}&body=${encodeURIComponent(lien)}`
  }
  const copier = async () => {
    try { await navigator.clipboard.writeText(lien); setCopie(true); setTimeout(() => setCopie(false), 2000) } catch { /* presse-papiers refusé */ }
  }
  return <div className="vpc">
    <p className="vpc-txt">{tr("POP Forge s’installe sur un PC Windows, là où tourne UEFN. Envoyez-vous le lien pour l’ouvrir sur votre PC.")}</p>
    <div className="vpc-btns">
      <button type="button" className="vbtn creux" onClick={envoyer}><Send size={16} />{tr("M’envoyer le lien")}</button>
      <button type="button" className="vbtn creux" onClick={copier} aria-live="polite"><Copy size={16} />{copie ? tr("Lien copié") : tr("Copier le lien")}</button>
    </div>
  </div>
}
