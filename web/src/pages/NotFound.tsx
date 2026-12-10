// Vraie page 404 (#1234) : le serveur répond 404 à une adresse inconnue et le signale par <meta name="pop-statut">.
import { useEffect } from 'react'
import { tr } from '../i18n/t'
import { LegalLinks } from './Legal'

/** Adresse chargée par le navigateur que le serveur a déclarée inconnue (pas une navigation faite ensuite). */
const CHEMIN_404 = document.querySelector('meta[name="pop-statut"]')?.getAttribute('content') === '404' ? location.pathname : null
export const est404 = (chemin: string) => chemin === CHEMIN_404

export default function NotFound() {
  useEffect(() => { document.title = tr("Page introuvable") + ' · POP' }, [])
  return <div className="auth app auth-a">
    <main className="auth-a-form">
      <a href="/" className="auth-a-logo" aria-label={tr("Retour au site")}><img src="/logo.png" alt="" /><small>FORGE</small></a>
      <h1>{tr("Page introuvable")}</h1>
      <p className="auth-a-sous">{tr("Cette adresse ne mène à aucune page de POP. Vérifiez le lien, ou repartez de l’accueil ou de la documentation.")}</p>
      <a className="auth-a-btn" href="/" style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', textDecoration: 'none' }}>{tr("Retour à l’accueil")}</a>
      <a className="auth-a-cadre" href="/docs">{tr("Lire la documentation")}</a>
    </main>
    <LegalLinks className="auth-legal" />
  </div>
}
