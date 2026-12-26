import { useCallback, useEffect, useRef, useState } from 'react';
import { Navigate, Route, Routes, useLocation } from 'react-router';
import { Footer } from './components/Footer';
import { Header } from './components/Header';
import { SearchDialog } from './components/SearchDialog';
import { pages } from './lib/content';
import { DocsPage } from './pages/DocsPage';
import { Home } from './pages/Home';
import { NotFound } from './pages/NotFound';

export function App() {
  const [searching, setSearching] = useState(false);
  const close = useCallback(() => setSearching(false), []);

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        setSearching((s) => !s);
      }
    };
    addEventListener('keydown', onKey);
    return () => removeEventListener('keydown', onKey);
  }, []);

  return (
    <>
      <a
        href="#content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-3 focus:top-3 focus:z-50 rounded bg-accent px-3 py-2 text-sm font-semibold text-accent-ink"
      >
        Skip to content
      </a>
      <Header onSearch={() => setSearching(true)} />
      <ScrollManager />
      <Routes>
        <Route path="/" element={<Home />} />
        <Route path="/docs" element={<Navigate to={`/docs/${pages[0]?.slug ?? 'introduction'}`} replace />} />
        <Route path="/docs/:slug" element={<DocsPage />} />
        <Route path="*" element={<NotFound />} />
      </Routes>
      <Footer />
      <SearchDialog open={searching} onClose={close} />
    </>
  );
}

function ScrollManager() {
  const { pathname, hash } = useLocation();
  const first = useRef(true);
  useEffect(() => {
    const initial = first.current;
    first.current = false;
    if (hash) document.getElementById(decodeURIComponent(hash.slice(1)))?.scrollIntoView();
    else if (!initial) scrollTo({ top: 0, behavior: 'instant' });
  }, [pathname, hash]);
  return null;
}
