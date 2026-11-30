import React, { Suspense, lazy } from 'react'
import ReactDOM from 'react-dom/client'
import { BrowserRouter, Route, Routes, useParams, Navigate, useLocation } from 'react-router-dom'
import Legal, { isLegalPath } from './pages/Legal'
// Polices servies par POP (pas par Google) : aucune adresse IP de visiteur n'est envoyée à un tiers.
import '@fontsource/plus-jakarta-sans/400.css'
import '@fontsource/plus-jakarta-sans/500.css'
import '@fontsource/plus-jakarta-sans/600.css'
import '@fontsource/plus-jakarta-sans/700.css'
import '@fontsource/geist-mono/400.css'
import '@fontsource/geist-mono/500.css'
import './styles.css'
import { AppProvider, useApp } from './state'
import Layout from './components/Layout'
import { Login, Signup, Onboarding, InviteAccept, PublicPage, ResetPassword, VerifyEmail, Activate, Welcome, FirstPassword } from './pages/Auth'
import Home from './pages/Home'
import { Paywall } from './components/Billing'
import { siteRoutes } from './siteRoutes'
import { tr } from './i18n/t'
const Landing = lazy(() => import('./pages/Landing'))
const Docs = lazy(() => import('./pages/Docs'))
const Admin = lazy(() => import('./pages/Admin'))
const Authorize = lazy(() => import('./pages/Authorize'))
const Organizer = lazy(() => import('./pages/Organizer'))
const Forge = lazy(() => import('./pages/Forge'))
const ForgeTerminal = lazy(() => import('./pages/ForgeTerminal'))
const enForge = () => { const w = window as any; return !!(w.__TAURI__?.core?.invoke ?? w.__TAURI_INTERNALS__?.invoke) }
const L = (C: any) => <Suspense fallback={<main className="content"><p className="muted" style={{ padding: 28 }}>{tr("Chargement…")}</p></main>}><C /></Suspense>

function Gate() {
  const { me, loading } = useApp()
  const loc = useLocation()
  // Pages légales : lisibles avec ou sans compte, sans passer par l'application.
  if (isLegalPath(loc.pathname)) return <Legal />
  // Documentation (#784) : publique, avec ou sans compte, hors de l'application.
  if (loc.pathname === '/docs' || loc.pathname.startsWith('/docs/')) return <Suspense fallback={<div className="auth" />}><Routes>
    <Route path="/docs" element={<Docs />} /><Route path="/docs/:lang" element={<Docs />} /><Route path="/docs/:lang/:slug" element={<Docs />} />
  </Routes></Suspense>
  if (loading) return <div className="auth" />
  if (!me) return <Routes>
    <Route path="/" element={<Suspense fallback={<div className="auth" />}><Landing /></Suspense>} />
    <Route path="/inscription" element={<Signup />} />
    <Route path="*" element={<Login />} />
  </Routes>
  // Connexion OAuth d'une IA (#285) : la page « Autoriser » passe avant tout le reste de l'application.
  if (loc.pathname === '/autoriser' && !me.must_change_password) return <Suspense fallback={<div className="auth" />}><Authorize /></Suspense>
  if (me.must_change_password) return <FirstPassword />
  if (me.billing_state === 'expired') return <Paywall />
  // Connecté depuis la page de connexion : on part sur l'accueil (l'adresse ne reste pas « /connexion »).
  if (['/connexion', '/inscription'].includes(loc.pathname)) return <Navigate to="/" replace />
  if (me.studios.length === 0) return <Onboarding />
  // Dans POP Forge (#846), tout passe par Forge : les écrans de gestion du site s'y ouvrent, sous /forge/… (le garde de
  // navigation de Forge renvoie toute autre adresse au navigateur ; Forge remet /forge devant une adresse du site).
  if (enForge()) return loc.pathname === '/forge/terminal' ? L(ForgeTerminal) : L(Forge)
  // Forge contient déjà le relais : pas d'écran de bienvenue du site (« Télécharger POP Forge ») dans Forge, son
  // Accueil relie UEFN lui-même (test de Kl1600 du 24/11).
  if (me.studios.every(s => s.maps.length === 0) && !loc.pathname.startsWith('/forge')) return <Welcome />
  return (
    <Routes>
      {/* POP Forge (#78) : interface propre de l'application de bureau, sans la barre du site. */}
      {/* La vitrine reste visible quand on est connecté (#777) : logo POP de la barre latérale → /vitrine. */}
      <Route path="vitrine" element={<Suspense fallback={<div className="auth" />}><Landing /></Suspense>} />
      <Route path="forge" element={L(Forge)} />
      <Route path="forge/terminal" element={L(ForgeTerminal)} />
      <Route element={<Layout />}>
        <Route index element={<Home />} />
        {siteRoutes()}
        <Route path="admin" element={L(Admin)} />
        <Route path="*" element={<Home />} />
      </Route>
    </Routes>
  )
}

function InviteRoute() {
  const { token } = useParams()
  return <InviteAccept token={token!} />
}
function ResetRoute() {
  const { token } = useParams()
  return <ResetPassword token={token!} />
}
function VerifyRoute() {
  const { token } = useParams()
  return <VerifyEmail token={token!} />
}
function LinkRoute() {
  const { token } = useParams()
  return <PublicPage token={token!} />
}

ReactDOM.createRoot(document.getElementById('root')!).render(
  <React.StrictMode>
    <BrowserRouter>
      <AppProvider>
        <Routes>
          <Route path="/invitation/:token" element={<InviteRoute />} />
          <Route path="/lien/:token" element={<LinkRoute />} />
          <Route path="/reinitialiser/:token" element={<ResetRoute />} />
          <Route path="/verifier-email/:token" element={<VerifyRoute />} />
          <Route path="/activer" element={<Activate />} />
          <Route path="/*" element={<Gate />} />
        </Routes>
      </AppProvider>
    </BrowserRouter>
  </React.StrictMode>,
)
