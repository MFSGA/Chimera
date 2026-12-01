import { ProfileType } from './consts';
import CreateProfileModal from './create-profile-modal';

export default function CreateTransformModal({
  initialType = ProfileType.JavaScript,
}: {
  initialType?: ProfileType;
}) {
  const kind =
    initialType === ProfileType.Lua || initialType === ProfileType.Merge
      ? initialType
      : ProfileType.JavaScript;
  return <CreateProfileModal kind={kind} source="local" />;
}
