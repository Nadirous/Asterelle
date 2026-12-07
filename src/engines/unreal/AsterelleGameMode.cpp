#include "AsterelleGameMode.h"
#include "Camera/CameraActor.h"
#include "Camera/CameraComponent.h"
#include "Components/StaticMeshComponent.h"
#include "Dom/JsonObject.h"
#include "Engine/Engine.h"
#include "Engine/StaticMeshActor.h"
#include "Engine/World.h"
#include "GameFramework/DefaultPawn.h"
#include "GameFramework/PlayerController.h"
#include "HAL/Platform.h"
#include "InputCoreTypes.h"
#include "Materials/MaterialInstanceDynamic.h"
#include "Misc/FileHelper.h"
#include "Misc/Paths.h"
#include "Modules/ModuleManager.h"
#include "Serialization/JsonReader.h"
#include "Serialization/JsonSerializer.h"

IMPLEMENT_PRIMARY_GAME_MODULE(FDefaultGameModuleImpl, AsterelleGame, "AsterelleGame");

namespace
{
    const TArray<TSharedPtr<FJsonValue>> Empty;
    const TArray<TSharedPtr<FJsonValue>>& Entries(const TSharedPtr<FJsonObject>& Object, const FString& Key)
    {
        const TArray<TSharedPtr<FJsonValue>>* Values = nullptr;
        return Object && Object->TryGetArrayField(Key, Values) && Values ? *Values : Empty;
    }
    FString Value(const TSharedPtr<FJsonObject>& Object, const FString& Name)
    {
        FString Result;
        if (Object) Object->TryGetStringField(Name, Result);
        return Result;
    }
    FColor Shade(const FString& Name)
    {
        static const TMap<FString, FString> Shades = {
            {TEXT("grass"), TEXT("718466")}, {TEXT("moss"), TEXT("7d925b")}, {TEXT("clay"), TEXT("ab7862")},
            {TEXT("water"), TEXT("477d95")}, {TEXT("pine"), TEXT("537a48")}, {TEXT("slate"), TEXT("8585a4")},
            {TEXT("checkpoint"), TEXT("bd8be9")}, {TEXT("exit"), TEXT("ffc28b")}, {TEXT("gate"), TEXT("c87da8")},
            {TEXT("crystal"), TEXT("a0e9fb")}, {TEXT("player"), TEXT("ffffff")}, {TEXT("switch"), TEXT("ffe19b")},
            {TEXT("item"), TEXT("faafd2")}, {TEXT("flowers"), TEXT("edb1ae")}
        };
        const FString* Hex = Shades.Find(Name);
        return FColor::FromHex(Hex ? *Hex : TEXT("666386"));
    }
}

AAsterelleGameMode::AAsterelleGameMode()
{
    DefaultPawnClass = ADefaultPawn::StaticClass();
    PrimaryActorTick.bCanEverTick = true;
}

void AAsterelleGameMode::BeginPlay()
{
    Super::BeginPlay();
    SetActorTickEnabled(false);
    FString Text;
    const FString Path = FPaths::Combine(FPaths::ProjectContentDir(), TEXT("AsterelleData"), TEXT("Projet.json"));
    if (!FFileHelper::LoadFileToString(Text, *Path)) return;
    TSharedPtr<FJsonObject> Project;
    const auto Reader = TJsonReaderFactory<>::Create(Text);
    if (!FJsonSerializer::Deserialize(Reader, Project) || !Project) return;
    for (const auto& Entry : Entries(Project, TEXT("levels")))
        if (Entry->Type == EJson::Object) Levels.Add(Entry->AsObject());
    if (Levels.IsEmpty()) return;
    LoadLevel(0);
    SetActorTickEnabled(Width > 0);
}

AStaticMeshActor* AAsterelleGameMode::Piece(int32 Index, const FString& Kind, float Tall, float Size, float Elevation)
{
    auto* Actor = GetWorld()->SpawnActor<AStaticMeshActor>(Position(Index, Elevation + Tall * 50.f), FRotator::ZeroRotator);
    if (!Actor) return nullptr;
    auto* Mesh = Actor->GetStaticMeshComponent();
    Mesh->SetMobility(EComponentMobility::Movable);
    Mesh->SetCollisionEnabled(ECollisionEnabled::NoCollision);
    static auto* Cube = LoadObject<UStaticMesh>(nullptr, TEXT("/Engine/BasicShapes/Cube.Cube"));
    Mesh->SetStaticMesh(Cube);
    Actor->SetActorScale3D(FVector(Size, Size, Tall));
    auto& Style = Materials.FindOrAdd(Kind);
    if (!Style.IsValid())
    {
        auto* Base = LoadObject<UMaterialInterface>(nullptr, TEXT("/Engine/BasicShapes/BasicShapeMaterial.BasicShapeMaterial"));
        if (Base)
        {
            auto* Tint = UMaterialInstanceDynamic::Create(Base, this);
            Tint->SetVectorParameterValue(TEXT("Color"), FLinearColor(Shade(Kind)));
            Style = Tint;
        }
    }
    if (Style.IsValid()) Mesh->SetMaterial(0, Style.Get());
    Pieces.Add(Actor);
    return Actor;
}

FVector AAsterelleGameMode::Position(int32 Index, float Elevation) const
{
    return FVector((Index % Width) * 100.f, (Index / Width) * 100.f, Elevation);
}

FString AAsterelleGameMode::Tile(const FString& Layer, int32 Index) const
{
    const auto& Data = Entries(Level, Layer);
    return Data.IsValidIndex(Index) && Data[Index]->Type == EJson::String ? Data[Index]->AsString() : FString();
}

int32 AAsterelleGameMode::Points(const FString& Key) const
{
    const TSharedPtr<FJsonObject>* Scores = nullptr;
    int32 Result = 0;
    if (Level->TryGetObjectField(TEXT("score"), Scores) && Scores && *Scores) (*Scores)->TryGetNumberField(Key, Result);
    return Result;
}

void AAsterelleGameMode::LoadLevel(int32 Index, int32 Entry)
{
    if (!Levels.IsValidIndex(Index)) return;
    for (auto& Actor : Pieces) if (Actor.IsValid()) Actor->Destroy();
    Pieces.Reset(); Doors.Reset(); OpenDoors.Reset(); Checkpoints.Reset(); Items.Reset();
    Current = Index; Level = Levels[Index];
    Width = Level->GetIntegerField(TEXT("width"));
    Height = Level->GetIntegerField(TEXT("height"));
    if (Width < 1 || Height < 1 || Width > 40 || Height > 40) return;
    Cell = FMath::Clamp(Entry == INDEX_NONE ? Level->GetIntegerField(TEXT("spawn")) : Entry, 0, Width * Height - 1);
    Checkpoint = Cell; Finished = false; Started = GetWorld()->GetTimeSeconds();
    for (int32 I = 0; I < Width * Height; ++I)
    {
        Piece(I, Tile(TEXT("ground"), I), .08f, .99f, -8.f);
        const FString Decoration = Tile(TEXT("decor"), I);
        if (!Decoration.IsEmpty()) Piece(I, Decoration, .3f, .52f);
        const FString Wall = Tile(TEXT("walls"), I);
        if (!Wall.IsEmpty())
        {
            auto* Obstacle = Piece(I, Wall, .55f, .95f);
            if (Wall == TEXT("gate")) Doors.Add(I, Obstacle);
        }
        const FString Object = Tile(TEXT("objects"), I);
        if (Object == TEXT("exit") || Object == TEXT("checkpoint") || Object == TEXT("switch")) Piece(I, Object, .12f, .65f);
        else if (Object == TEXT("crystal") || Object == TEXT("item")) Items.Add(I, Piece(I, Object, .36f, .31f));
    }
    Player = Piece(Cell, TEXT("player"), .7f, .46f);
    if (!Camera.IsValid()) Camera = GetWorld()->SpawnActor<ACameraActor>();
    if (Camera.IsValid())
    {
        Camera->SetActorLocationAndRotation(FVector((Width-1)*50.f, (Height-1)*50.f, 2500.f), FRotator(-90.f, -90.f, 0.f));
        auto* Lens = Camera->GetCameraComponent();
        Lens->ProjectionMode = ECameraProjectionMode::Orthographic;
        Lens->OrthoWidth = FMath::Max(Height * 170.f, Width * 170.f) + 110.f;
        if (auto* Control = GetWorld()->GetFirstPlayerController())
        {
            Control->bAutoManageActiveCameraTarget = false;
            Control->SetViewTarget(Camera.Get());
        }
    }
    Status(Value(Level, TEXT("title")) + TEXT(" — Flèches : déplacement, E : interagir, R : recommencer"));
}

void AAsterelleGameMode::Tick(float DeltaSeconds)
{
    Super::Tick(DeltaSeconds);
    if (!Level || !Player.IsValid()) return;
    auto* Control = GetWorld()->GetFirstPlayerController();
    if (!Control) return;
    if (Control->WasInputKeyJustPressed(EKeys::R)) { Score = 0; LoadLevel(Current); return; }
    if (Control->WasInputKeyJustPressed(EKeys::BackSpace)) { Cell = Checkpoint; Player->SetActorLocation(Position(Cell, 35.f)); }
    const float Now = GetWorld()->GetTimeSeconds();
    const int32 Timer = Level->GetIntegerField(TEXT("timer"));
    if (Finished) return;
    if (Timer > 0 && Now-Started >= Timer) { Finished = true; Status(TEXT("Temps écoulé")); return; }
    if (Control->WasInputKeyJustPressed(EKeys::E)) Interact();
    if (Now < NextMove) return;
    if (Control->IsInputKeyDown(EKeys::Up)) Move(0,-1);
    else if (Control->IsInputKeyDown(EKeys::Down)) Move(0,1);
    else if (Control->IsInputKeyDown(EKeys::Left)) Move(-1,0);
    else if (Control->IsInputKeyDown(EKeys::Right)) Move(1,0);
}

void AAsterelleGameMode::Interact()
{
    for (const auto& Entry : Entries(Level, TEXT("switches")))
    {
        const auto Rule = Entry->AsObject();
        if (Rule->GetIntegerField(TEXT("cell")) != Cell) continue;
        for (const auto& Door : Entries(Rule, TEXT("gates")))
        {
            const int32 Index = int32(Door->AsNumber());
            const bool Open = Value(Rule, TEXT("mode")) != TEXT("toggle") || !OpenDoors.Contains(Index);
            if (Open) OpenDoors.Add(Index); else OpenDoors.Remove(Index);
            if (auto* SceneDoor = Doors.Find(Index); SceneDoor && SceneDoor->IsValid()) SceneDoor->Get()->SetActorHiddenInGame(Open);
        }
    }
}

void AAsterelleGameMode::Move(int32 DX, int32 DY)
{
    NextMove = GetWorld()->GetTimeSeconds() + .14f;
    const int32 X = Cell % Width + DX, Y = Cell / Width + DY;
    if (X < 0 || Y < 0 || X >= Width || Y >= Height) return;
    const int32 Next = Y * Width + X;
    const FString Wall = Tile(TEXT("walls"), Next), Decor = Tile(TEXT("decor"), Next);
    if ((!Wall.IsEmpty() && (Wall != TEXT("gate") || !OpenDoors.Contains(Next))) || Tile(TEXT("ground"), Next) == TEXT("water") ||
        Decor == TEXT("pine") || Decor == TEXT("stone") || Decor == TEXT("fence")) return;
    Cell = Next;
    Player->SetActorLocation(Position(Cell, 35.f));
    const FString TileObject = Tile(TEXT("objects"), Cell);
    TWeakObjectPtr<AStaticMeshActor> Item;
    if (Items.RemoveAndCopyValue(Cell, Item))
    {
        if (Item.IsValid()) Item->Destroy();
        if (TileObject == TEXT("crystal")) { Score += Points(TEXT("crystal")); Status(TEXT("Cristal ramassé")); }
    }
    if (TileObject == TEXT("checkpoint"))
    {
        Checkpoint = Cell;
        if (!Checkpoints.Contains(Cell)) { Score += Points(TEXT("checkpoint")); Checkpoints.Add(Cell); }
        Status(TEXT("Repère enregistré"));
    }
    if (TileObject != TEXT("exit")) return;
    Score += Points(TEXT("exit"));
    for (const auto& Exit : Entries(Level, TEXT("exits")))
    {
        const auto Link = Exit->AsObject();
        if (Link->GetIntegerField(TEXT("cell")) != Cell) continue;
        const FString Destination = Value(Link, TEXT("levelId"));
        const auto Found = Levels.IndexOfByPredicate([&](const auto& Candidate) { return Value(Candidate, TEXT("id")) == Destination; });
        if (Found != INDEX_NONE) { LoadLevel(Found, Link->GetIntegerField(TEXT("entry"))); return; }
    }
    Finished = true;
    Status(TEXT("Sortie atteinte"));
}

void AAsterelleGameMode::Status(const FString& Message) const
{
    if (GEngine) GEngine->AddOnScreenDebugMessage(1031, 5.f, FColor::White,
        FString::Printf(TEXT("%s  ·  %d pts"), *Message, Score));
}
