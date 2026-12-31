import { createFileRoute } from '@tanstack/react-router';
import { useState } from 'react';
import { z } from 'zod';
import { InspectViewer } from '@/pages/(main)/main/profiles/inspect/route';

export const Route = createFileRoute('/(inspector)/candidate-config/')({
  component: CandidateConfigPage,
  validateSearch: z.object({ id: z.string() }),
});
function CandidateConfigPage() {
  const { id } = Route.useSearch();
  const [step, setStep] = useState<string>();
  return (
    <InspectViewer
      key={id}
      candidateId={id}
      stepParam={step}
      selectStep={setStep}
    />
  );
}
