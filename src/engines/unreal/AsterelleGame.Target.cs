using UnrealBuildTool;

public class AsterelleGameTarget : TargetRules
{
    public AsterelleGameTarget(TargetInfo target) : base(target)
    {
        Type = TargetType.Game;
        DefaultBuildSettings = BuildSettingsVersion.Latest;
        IncludeOrderVersion = EngineIncludeOrderVersion.Latest;
        ExtraModuleNames.Add("AsterelleGame");
    }
}
