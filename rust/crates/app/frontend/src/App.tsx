import {useEffect} from 'react';
import {ModoFocoWindow} from './components/ModoFocoWindow';

// Aplicativo real: só a janela do Modo Foco ocupando a janela inteira,
// sem barra de revisão, moldura simulada ou folha de compatibilidade.
export default function App() {
  useEffect(() => {
    document.documentElement.classList.add('dark');
  }, []);

  return (
    <div className="h-screen w-full" style={{backgroundColor: 'var(--mf-bg)'}}>
      <ModoFocoWindow />
    </div>
  );
}
