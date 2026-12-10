import type { ParagraphEdit } from '../types/guided';
import { proposedRevisionDiff } from './revisionDiff';
import { RevisionControls, type RevisionControlsProps } from './RevisionControls';

export function RevisionTitlePreview({ edit, ...controls }: RevisionControlsProps & { edit: ParagraphEdit }) {
  return (
    <div data-revision-proposal={controls.proposalId}>
      <RevisionControls {...controls} />
      <div className="text-center text-[1.875rem] font-semibold leading-[1.18]">
        {controls.display === 'original' ? edit.expected : proposedRevisionDiff(edit.expected, edit.replacement).map((segment, index) => {
          if (segment.kind === 'added') return <mark key={index} className="bg-control-hover text-inherit">{segment.text}</mark>;
          return <span key={index}>{segment.text}</span>;
        })}
      </div>
    </div>
  );
}
