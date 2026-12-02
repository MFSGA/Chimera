import { Button } from '@chimera/ui/button';
import OpenInNewRounded from '~icons/material-symbols/open-in-new-rounded';
import { openExternal } from '@/components/updater/open-external';
import { useLockFn } from '@/hooks/use-lock-fn';
import * as m from '@/paraglide/messages';
import {
  ItemContainer,
  ItemLabel,
  ItemLabelDescription,
  ItemLabelText,
  SettingsCard,
  SettingsCardContent,
  SettingsGroup,
  SettingsLabel,
} from '../../_modules/settings-card';

const openWiki = () => openExternal('https://mfsga.github.io/Proxy_WIKI/');
const openIssueReport = () =>
  openExternal('https://github.com/MFSGA/Chimera/issues/new/choose');
const openRepository = () => openExternal('https://github.com/MFSGA/Chimera');

function HelpLink({
  label,
  description,
  onOpen,
}: {
  label: string;
  description: string;
  onOpen: () => Promise<unknown>;
}) {
  const handleClick = useLockFn(onOpen);

  return (
    <SettingsCard>
      <SettingsCardContent asChild>
        <Button
          className="text-on-surface! h-auto w-full rounded-none px-5 text-left text-base"
          onClick={handleClick}
          data-slot="about-help-link"
        >
          <ItemContainer>
            <ItemLabel>
              <ItemLabelText>{label}</ItemLabelText>

              <ItemLabelDescription>{description}</ItemLabelDescription>
            </ItemLabel>

            <OpenInNewRounded className="text-on-surface-variant size-5 shrink-0" />
          </ItemContainer>
        </Button>
      </SettingsCardContent>
    </SettingsCard>
  );
}

export default function HelpLinks() {
  return (
    <div data-slot="about-help-links">
      <SettingsLabel>{m.settings_about_help_label()}</SettingsLabel>

      <SettingsGroup>
        <HelpLink
          label={m.header_help_action_wiki()}
          description={m.settings_about_help_wiki_description()}
          onOpen={openWiki}
        />

        <HelpLink
          label={m.header_help_action_issues()}
          description={m.settings_chimera_about_help_issues_description()}
          onOpen={openIssueReport}
        />

        <HelpLink
          label="GitHub"
          description={m.settings_about_help_github_description()}
          onOpen={openRepository}
        />
      </SettingsGroup>
    </div>
  );
}
