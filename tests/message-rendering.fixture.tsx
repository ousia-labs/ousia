import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { TypingText } from '../src/components/ai/typing-text';
import type { ParagraphReference } from '../src/types';
import '../src/index.css';

type Message = { text: string; animate?: boolean; references?: ParagraphReference[] };
const state = {
  show: (_message: Message) => {},
  started: 0,
  completed: 0,
  followed: [] as string[],
};
Object.assign(window, { __message: state });

function Fixture() {
  const [message, setMessage] = useState<Message>({ text: 'Ready.' });
  const [version, setVersion] = useState(0);
  state.show = next => {
    state.started = 0;
    state.completed = 0;
    state.followed = [];
    setMessage(next);
    setVersion(previous => previous + 1);
  };
  return <main style={{ width: 600, padding: 24 }}>
    <TypingText key={version} text={message.text} animate={message.animate ?? false}
      paragraphReferences={message.references}
      onStart={() => { state.started += 1; }}
      onComplete={() => { state.completed += 1; }}
      onParagraphReference={reference => { state.followed.push(reference.id); }} />
  </main>;
}

createRoot(document.getElementById('root')!).render(<Fixture />);
