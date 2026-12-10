import { useState } from 'react';
import { createRoot } from 'react-dom/client';
import { Button } from '../src/components/ui/button';
import { Dialog, DialogContent, DialogDescription, DialogTitle, DialogTrigger } from '../src/components/ui/dialog';
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from '../src/components/ui/dropdown-menu';
import { Select, SelectContent, SelectItem, SelectTrigger, SelectValue } from '../src/components/ui/select';
import { ScrollArea, ScrollBar } from '../src/components/ui/scroll-area';
import { Tooltip, TooltipContent, TooltipProvider, TooltipTrigger } from '../src/components/ui/tooltip';
import { setUiLocale } from '../src/i18n';
import '../src/index.css';

setUiLocale('en');
const animations: { slot?: string; state?: string; name: string }[] = [];
Object.assign(window, { __uiAnimations: animations });
document.addEventListener('animationstart', event => {
  if (event.target instanceof HTMLElement) {
    animations.push({ slot: event.target.dataset.slot, state: event.target.dataset.state,
      name: (event as AnimationEvent).animationName });
  }
});

function Fixture() {
  const [chosen, setChosen] = useState(0);
  return <main className="flex flex-col items-start gap-6 p-12">
    <DropdownMenu>
      <DropdownMenuTrigger asChild><Button>Actions</Button></DropdownMenuTrigger>
      <DropdownMenuContent>
        <DropdownMenuItem disabled onSelect={() => setChosen(-1)}>Unavailable</DropdownMenuItem>
        <DropdownMenuItem onSelect={() => setChosen(count => count + 1)}>Choose</DropdownMenuItem>
      </DropdownMenuContent>
    </DropdownMenu>
    <output data-testid="chosen">{chosen}</output>

    <Select defaultValue="alpha">
      <SelectTrigger aria-label="Model"><SelectValue /></SelectTrigger>
      <SelectContent position="popper">
        <SelectItem value="alpha">Alpha</SelectItem>
        <SelectItem value="unavailable" disabled>Unavailable model</SelectItem>
        <SelectItem value="beta">Beta</SelectItem>
      </SelectContent>
    </Select>

    <Dialog>
      <DialogTrigger asChild><Button>Preferences</Button></DialogTrigger>
      <DialogContent>
        <DialogTitle>Preferences</DialogTitle>
        <DialogDescription>Isolated interaction fixture.</DialogDescription>
        <label>Name<input aria-label="Name" /></label>
      </DialogContent>
    </Dialog>

    <TooltipProvider delayDuration={30}>
      <Tooltip>
        <TooltipTrigger asChild><Button>Help</Button></TooltipTrigger>
        <TooltipContent>Helpful detail</TooltipContent>
      </Tooltip>
    </TooltipProvider>

    <ScrollArea type="always" className="h-24 w-48">
      <div style={{ width: 500, height: 400 }}>Scrollable content</div>
      <ScrollBar orientation="horizontal" />
    </ScrollArea>

    <Button asChild><a href="#destination">Slotted link</a></Button>
    <Button disabled>Disabled button</Button>
  </main>;
}

createRoot(document.getElementById('root')!).render(<Fixture />);
