using UnrealBuildTool;

public class AsterelleGameEditorTarget : TargetRules
{
    public AsterelleGameEditorTarget(TargetInfo target) : base(target)
    {
        Type = TargetType.Editor;
        DefaultBuildSettings = BuildSettingsVersion.Latest;
        IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
        ExtraModuleNames.Add("AsterelleGame");
    }
}
