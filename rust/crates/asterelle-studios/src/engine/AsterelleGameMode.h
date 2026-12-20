#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "AsterelleGameMode.generated.h"

class FJsonObject;
class AStaticMeshActor;
class ACameraActor;
class UMaterialInterface;

UCLASS()
class ASTERELLEGAME_API AAsterelleGameMode : public AGameModeBase
{
    GENERATED_BODY()
public:
    AAsterelleGameMode();
    virtual void BeginPlay() override;
    virtual void Tick(float DeltaSeconds) override;

private:
    AStaticMeshActor* Piece(int32 Index, const FString& Kind, float Height, float Size, float Elevation = 0.f);
    FVector Position(int32 Index, float Elevation) const;
    void LoadLevel(int32 Index, int32 Entry = INDEX_NONE);
    void Move(int32 DX, int32 DY);
    FString Tile(const FString& Layer, int32 Index) const;
    int32 Points(const FString& Key) const;
    void Interact();
    void Status(const FString& Message) const;

    TArray<TSharedPtr<FJsonObject>> Levels;
    TSharedPtr<FJsonObject> Level;
    TArray<TWeakObjectPtr<AStaticMeshActor>> Pieces;
    TMap<int32, TWeakObjectPtr<AStaticMeshActor>> Doors, Items;
    TSet<int32> OpenDoors, Checkpoints;
    TMap<FString, TWeakObjectPtr<UMaterialInterface>> Materials;
    TWeakObjectPtr<AStaticMeshActor> Player;
    TWeakObjectPtr<ACameraActor> Camera;
    int32 Current = 0, Width = 0, Height = 0, Cell = 0, Checkpoint = 0, Score = 0;
    float NextMove = 0, Started = 0;
    bool Finished = false;
};
