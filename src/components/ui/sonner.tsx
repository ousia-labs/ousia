import type { ComponentProps } from 'react';
import { Toaster as Sonner } from 'sonner';

export function Toaster(props: ComponentProps<typeof Sonner>) {
  return (
    <Sonner
      position="bottom-right"
      duration={2200}
      offset={20}
      visibleToasts={2}
      toastOptions={{
        unstyled: true,
        classNames: {
          toast: 'flex min-w-[13rem] items-center rounded-xl bg-white px-4 py-3 text-neutral-900 shadow-[0_18px_48px_rgba(15,23,42,0.16)]',
          title: 'text-sm font-medium leading-5',
        },
      }}
      {...props}
    />
  );
}
