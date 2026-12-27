//! Dependency-free PC first-level stage core.
//!
//! The modules below are translated from the supplied PC executable and
//! original data. Frame input, animation playback, rendering, audio, and
//! higher-level actor dispatch remain callers of this core.

#[cfg(feature = "owner-data")]
pub mod pc_local_catalog;

pub mod pc_actor_animation;
pub mod pc_animation_bank_registry;
pub mod pc_player_action_effect;
pub mod pc_actor_packets;
pub mod pc_asset_repository;
pub mod pc_actor_separation;
pub mod pc_held_actor_follow;
pub mod pc_actor_spawn;
pub mod pc_stage_actor_color;
pub mod pc_assets;
pub mod pc_attack_object_scan;
pub mod pc_attack_point;
pub mod pc_background_packet;
pub mod pc_audio;
pub mod pc_actor_arrival_audio;
pub mod pc_bike_contact;
pub mod pc_breakable_box;
pub mod pc_car_body;
pub mod pc_car_body_update_debris;
pub mod pc_car_loop_audio;
pub mod pc_car_breakout;
pub mod pc_car_final_break;
pub mod pc_car_final_effects;
pub mod pc_car_transition_effects;
pub mod pc_camera;
pub mod pc_camera_target;
pub mod pc_campaign_character_registry;
pub mod pc_campaign_audio_bank;
pub mod pc_campaign_texture_pages;
pub mod pc_campaign_source_pages;
pub mod pc_character_skinning;
pub mod pc_character_texture_pages;
pub mod pc_collision;
pub mod pc_collision_math;
pub mod pc_actor_regions;
pub mod pc_firebox_fragment;
pub mod pc_car_wreck_motion;
pub mod pc_contact;
pub mod pc_corpse_lifecycle;
pub mod pc_damage;
pub mod pc_enemy_action_table;
pub mod pc_enemy_ai;
pub mod pc_enemy_attack;
pub mod pc_melee_sequence;
pub mod pc_missile_spawn;
pub mod pc_missile_motion;
pub mod pc_missile_splash;
pub mod pc_material_state;
pub mod pc_render_command_stream;
pub mod pc_enemy_death;
pub mod pc_enemy_movement;
pub mod pc_enemy_weapon;
pub mod pc_enemy_target;
pub mod pc_first_level_item_use;
pub mod pc_free_item_physics;
pub mod pc_free_item_actor_contact;
pub mod pc_front_menu;
pub mod pc_front_options;
pub mod pc_front_options_draw;
pub mod pc_character_select;
pub mod pc_score_name_entry;
pub mod pc_frontend_handoff;
pub mod pc_front_menu_draw;
pub mod pc_menu_font;
pub mod pc_frontend_text;
pub mod pc_frontend_camera;
pub mod pc_frontend_font_draw;
pub mod pc_frontend_logo_draw;
pub mod pc_frontend_source_pages;
pub mod pc_frontend_mesh_tables;
pub mod pc_frontend_scene;
pub mod pc_frontend_scene_runtime;
pub mod pc_frontend_scene_object_submissions;
pub mod pc_frontend_actor_draw;
pub mod pc_frontend_line_draw;
pub mod pc_frontend_character_catalog;
pub mod pc_frontend_sky_fill;
pub mod pc_frontend_draw_queue;
pub mod pc_frontend_render_requests;
pub mod pc_frontend_selection_render_requests;
pub mod pc_frontend_selection_frame;
pub mod pc_frontend_opening_frame;
pub mod pc_frontend_opening_source;
pub mod pc_frontend_frame_producer;
pub mod pc_frontend_selection_source;
pub mod pc_frontend_runtime;
pub mod pc_frontend_actor_runtime;
pub mod pc_frontend_actor_pose;
pub mod pc_frontend_scene_catalog;
pub mod pc_hud_font;
pub mod pc_hud_score;
pub mod pc_hud_health;
pub mod pc_high_scores;
pub mod pc_high_score_view;
pub mod pc_frontend_score_packets;
pub mod pc_hydrant;
pub mod pc_impact_effects;
pub mod pc_line_effect;
pub mod pc_charge_trail;
pub mod pc_owned_blast;
pub mod pc_thrown_actor_callback;
pub mod pc_item_consumables;
pub mod pc_item_projectile;
pub mod pc_item_projectile_selectors;
pub mod pc_item_projectile_impacts;
pub mod pc_item_update_registry;
pub mod pc_effect_registry;
pub mod pc_smoke_style;
pub mod pc_island_fragment;
pub mod pc_jeep_collision;
pub mod pc_kick_object_effect;
pub mod pc_item_acquisition;
pub mod pc_item_drop;
pub mod pc_level_data;
pub mod pc_menu_actor_init;
pub mod pc_player_character;
pub mod pc_rail_alignment;
pub mod pc_actor_hud_name;
pub mod pc_model_vertices;
pub mod pc_model_initial_height;
pub mod pc_mod_faces;
pub mod pc_movement;
pub mod pc_object_collision;
pub mod pc_object_interactions;
pub mod pc_player_active_movement;
pub mod pc_two_player_tether;
pub mod pc_player_animation_choice;
pub mod pc_player_facing;
pub mod pc_player_special_motion;
pub mod pc_player_actor_proximity;
pub mod pc_player_grapple;
pub mod pc_player_carried_action;
pub mod pc_player_attack_history;
pub mod pc_player_idle_transition;
pub mod pc_player_input;
pub mod pc_player_object_contact;
pub mod pc_live_player_suit_contact;
pub mod pc_player_object_pose;
pub mod pc_player_runtime;
pub mod pc_player_startup;
pub mod pc_point_probe;
pub mod pc_pose_joints;
pub mod pc_rng;
pub mod pc_rng_stream;
pub mod pc_scene_callback_inputs;
pub mod pc_scene_draw_list;
pub mod pc_scene_frame;
pub mod pc_live_scene_render_adapter;
pub mod pc_live_mod_projector;
pub mod pc_scene_matrix;
pub mod pc_scene_model_callbacks;
pub mod pc_screen_clip;
pub mod pc_spawn_item;
pub mod pc_stage_box_objects;
pub mod pc_stage_camera;
pub mod pc_stage_held_item_action;
pub mod pc_stage_control;
pub mod pc_stage31_gate;
pub mod pc_stage51_gate;
pub mod pc_stage51_host;
pub mod pc_stage51_door_textures;
pub mod pc_stage51_map_binding;
pub mod pc_stage51_surface_binding;
pub mod pc_stage31_scene_catalog;
pub mod pc_stage31_source_pages;
pub mod pc_stage_exit;
pub mod pc_entry_weapon_reward;
pub mod pc_score_awards;
pub mod pc_stage_scene_resources;
pub mod pc_stage_scene_renderer;
pub mod pc_scene_visibility;
pub mod pc_stage11_scene_catalog;

pub mod pc_stage12_source_pages;
pub mod pc_stage12_scene_catalog;
pub mod pc_stage13_scene_catalog;
pub mod pc_stage13_source_pages;
pub mod pc_stage14_scene_catalog;
pub mod pc_stage14_source_pages;
pub mod pc_stage15_scene_catalog;
pub mod pc_stage15_source_pages;
pub mod pc_stage21_scene_catalog;
pub mod pc_stage22_collision_gates;
pub mod pc_stage21_traffic;
pub mod pc_stage21_taxi;
pub mod pc_stage21_daycar;
pub mod pc_stage21_helicopter;
pub mod pc_stage21_helicopter_strike;
pub mod pc_stage21_source_pages;
pub mod pc_stage22_source_pages;
pub mod pc_actor_held_model;
pub mod pc_actor_held_adjustment;
pub mod pc_attack_frame_callback;
pub mod pc_special_transform_motion;
pub mod pc_special_joint_point;
pub mod pc_held_item_actor_contact;
pub mod pc_transform_reset;
pub mod pc_player_life;
pub mod pc_shared_effect;
pub mod pc_stage0_door_heading;
pub mod pc_combat_audio;
pub mod pc_character_projection;
pub mod pc_character_model_origin;
pub mod pc_projection;
pub mod pc_effect_sprite;
pub mod pc_impact_view;
pub mod pc_enemy_grab;
pub mod pc_falling_effect;
pub mod pc_mixer_state;
pub mod pc_terrain_descriptors;
pub mod pc_terrain_projection;
pub mod pc_hud_font_widths;
pub mod pc_model_vertices_mode1;
pub mod pc_depth_bins;
pub mod pc_stage_mesh_tables;
pub mod pc_stage_gate_activation;
pub mod pc_stage_initial_state;
pub mod pc_stage_progression;
pub mod pc_stage_runtime;
pub mod pc_stage_spawn;
pub mod pc_stage_spawn_items;
pub mod pc_stage_suit_playback;
pub mod pc_stage_vehicle;
pub mod pc_vehicle_contact;
pub mod pc_vehicle_body_hit;
pub mod pc_vehicle_body_40;
pub mod pc_vehicle_body_breakout;
pub mod pc_vehicle_body_transition;
pub mod pc_vehicle_audio;
pub mod pc_stage_world;
pub mod pc_stage_object_updates;
pub mod pc_suit_runtime;
pub mod pc_terrain_faces;
pub mod pc_terrain_draws;
pub mod pc_terrain_packets;
pub mod pc_terrain_texture_pixels;
pub mod pc_tl_draw_stream;

pub mod pc_bouncing_item;

pub mod pc_player_pick2_drink;


pub mod pc_registered_model_lookup;

pub mod pc_grenade_explosion;
pub mod pc_script_gate_host;
pub mod pc_stage31_visibility;

pub mod pc_window_break;

pub mod pc_breakable_prop;
pub mod pc_prop_motion;
pub mod pc_broken_pipe;

pub mod pc_vehicle_shell_hit;
pub mod pc_vehicle_shell_init;
pub mod pc_vehicle_shell_motion;

pub mod pc_stage41_gate;

pub mod pc_stage41_gate_object;

pub mod pc_campaign_exit;

pub mod pc_stage41_scene_catalog;

pub mod pc_stage41_source_pages;

pub mod pc_script_command20;

pub mod pc_stage41_runtime;
pub mod pc_stage41_camera;
pub mod pc_stage51_camera;
pub mod pc_stage32_camera;
pub mod pc_stage65_camera;
pub mod pc_scripted_object_commands;
pub mod pc_scripted_sequence;
pub mod pc_helicopter_flight;
pub mod pc_helicopter_audio;
pub mod pc_scripted_truck;
pub mod pc_scripted_sequence_host;
pub mod pc_explosive_prop;
pub mod pc_security_door;
pub mod pc_stage61_camera;

pub mod pc_stage41_map_binding;

pub mod pc_stage41_surface_binding;
pub mod pc_stage41_train_draw;

pub mod pc_scene_static_initializer;

pub mod pc_ordered_stage_map;
pub mod pc_ordered_stage_heights;

pub mod pc_ordered_map_assets;
pub mod pc_ordered_object_collision;

pub mod pc_script_lock;

pub mod pc_fixture_damage;
pub mod pc_vulkan_actions;
pub mod pc_vulkan_contact;
pub mod pc_vulkan_controller;
pub mod pc_vulkan_planner;
pub mod pc_wall_gate;

pub mod pc_stage62_camera;
pub mod pc_boss_stage_camera;
pub mod pc_stage63_camera;
pub mod pc_stage64_camera;
pub mod pc_stage63_surface_binding;
pub mod pc_aircraft_door;

pub mod pc_hover_bike_spawn;

pub mod pc_hover_bike_motion;
pub mod pc_hover_bike_audio;
pub mod pc_stage_ambient_audio;
pub mod pc_hover_bike_camera;

pub mod pc_bus_breakup;

pub mod pc_stage33_camera;
pub mod pc_stage33a_camera;

pub mod pc_jet_flight;

pub mod pc_jet_trail;

pub mod pc_jet_ribbon;

pub mod pc_stage66_crossing;

pub mod pc_line_ribbon;

pub mod pc_stage72_motion;

pub mod pc_cryo_chamber;

pub mod pc_cryo_elevator;


pub mod pc_stage11_scene_origins;

pub mod pc_ordinary_actor_family;

pub mod pc_airborne_actor_drop;

pub mod pc_actor_motion_constants;

pub mod pc_stage71_camera;

pub mod pc_stage72_camera;

pub mod pc_background_helicopter;

pub mod pc_actor_contact_status;

pub mod pc_driver_pair_actions;

pub mod pc_static_scene_walk;

pub mod pc_actor_controller_wrappers;

pub mod pc_stage21_streaming_helicopter;

pub mod pc_actor_environment_suffix;

pub mod pc_stage21_streaming_truck;

pub mod pc_stage21_streaming_traffic;

pub mod pc_cross_traffic;

pub mod pc_vehicle_wheel_dust;

pub mod pc_stage72_environment_draw;

pub mod pc_stage72_sky;

pub mod pc_background_scene_motion;

pub mod pc_ambient_scene_callbacks;

pub mod pc_stage14_explosion;

#[path="pc_office_exit_door.rs"]pub mod pc_office_exit_door;

#[path="pc_stage22_demolition.rs"]pub mod pc_stage22_demolition;

#[path="pc_stage15_opening.rs"]pub mod pc_stage15_opening;
#[path="pc_scene_debris.rs"]pub mod pc_scene_debris;

#[path="pc_stage15_helicopter.rs"]pub mod pc_stage15_helicopter;

#[path="pc_player_trail.rs"]pub mod pc_player_trail;

#[path="pc_opening_dust_draw.rs"]pub mod pc_opening_dust_draw;

pub mod pc_player_hold_choice;

pub mod pc_sky_recipe;

pub mod pc_mace_held_combo;

pub mod pc_selected_hold_followup;

pub mod pc_cinematic_model_draw;

pub mod pc_player_control_admission;

pub mod pc_unarmed_contact_response;

pub mod pc_player_ground_jump;

// Keep direct rustc probes and offline tests usable. The distribution host
// explicitly disables the research feature and requires installed data.

