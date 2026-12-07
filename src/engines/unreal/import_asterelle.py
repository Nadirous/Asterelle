import json
from pathlib import Path

import unreal

MAP = '/Game/Asterelle/Jeu'
FOLDER = '/Game/Asterelle/Decor'


def number_color(hex_color):
    value = hex_color.removeprefix('#')
    return unreal.LinearColor(r=int(value[0:2], 16) / 255, g=int(value[2:4], 16) / 255,
                              b=int(value[4:6], 16) / 255, a=1)


def import_scene():
    if unreal.EditorAssetLibrary.does_asset_exist(MAP):
        return
    data_path = Path(unreal.Paths.project_content_dir()) / 'AsterelleData'
    data = json.loads((data_path / 'Projet.json').read_text(encoding='utf-8'))
    design = data.get('scene')
    level_editor = unreal.get_editor_subsystem(unreal.LevelEditorSubsystem)
    editor = unreal.get_editor_subsystem(unreal.EditorActorSubsystem)
    tools = unreal.AssetToolsHelpers.get_asset_tools()
    model = data_path / 'Decor.glb'
    meshes = []
    if design and model.is_file():
        task = unreal.AssetImportTask()
        for name, value in {
            'filename': str(model.resolve()), 'destination_path': FOLDER, 'automated': True,
            'replace_existing': False, 'save': True,
        }.items():
            task.set_editor_property(name, value)
        tools.import_asset_tasks([task])
        meshes = [asset for asset in task.get_objects() if isinstance(asset, unreal.StaticMesh)]
        if not meshes:
            raise RuntimeError('Le décor GLB n’a pas été importé. Vérifie le plugin Interchange et relance l’éditeur.')
    unreal.EditorAssetLibrary.make_directory('/Game/Asterelle')
    if not level_editor.new_level(MAP, False):
        raise RuntimeError('Le niveau Asterelle n’a pas été créé.')
    zero = unreal.Vector()
    for mesh in meshes:
        body = mesh.get_editor_property('body_setup')
        if body:
            body.set_editor_property('collision_trace_flag', unreal.CollisionTraceFlag.CTF_USE_COMPLEX_AS_SIMPLE)
            editor_asset = unreal.EditorAssetLibrary.get_path_name_for_loaded_asset(mesh)
            unreal.EditorAssetLibrary.save_asset(editor_asset)
        actor = editor.spawn_actor_from_class(unreal.StaticMeshActor, zero)
        mesh_component = actor.get_editor_property('static_mesh_component')
        mesh_component.set_static_mesh(mesh)
        actor.set_actor_label(mesh.get_name())
    position = unreal.Vector(0, 0, 300)
    direction = unreal.Rotator()
    if design:
        x, y, z = design['point']
        position = unreal.Vector(-100 * z, 100 * x, 100 * y)
        direction = unreal.Rotator(yaw=-design['angle'])
    editor.spawn_actor_from_class(unreal.PlayerStart, position, direction)
    sun = editor.spawn_actor_from_class(unreal.DirectionalLight, unreal.Vector(0, 0, 450),
                                        unreal.Rotator(pitch=-(design or {}).get('height', 50), yaw=(design or {}).get('azimuth', 40)))
    light = sun.get_component_by_class(unreal.DirectionalLightComponent)
    light.set_intensity(3.0 * (design or {}).get('power', 2.0))
    light.set_light_color(number_color((design or {}).get('color', '#fff2df')))
    if design:
        editor.spawn_actor_from_class(unreal.SkyLight, zero)
    else:
        floor = editor.spawn_actor_from_class(unreal.SkyLight, zero)
        floor.set_actor_label('Lumière ambiante')
    level_editor.save_current_level()
    unreal.log('Asterelle : carte Jeu enregistrée dans /Game/Asterelle.')


def run():
    try:
        import_scene()
    except Exception as error:
        unreal.log_error(f'Asterelle : {error}')


run()
