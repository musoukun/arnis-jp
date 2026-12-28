# As and at a new car: the happy ghast whose back carries the riders down. It is not written with the
# world, because versions before 1.21.6 do not know it.
execute on passengers if entity @s[type=happy_ghast] run return 0
summon minecraft:happy_ghast ~ ~ ~ {Tags:["arnis.lift_part","arnis.lift_seat"],NoAI:true,Silent:true,Invulnerable:true,PersistenceRequired:true,Team:"arnis.lift",DeathLootTable:"minecraft:empty",active_effects:[{id:"minecraft:invisibility",duration:-1,show_particles:false}],attributes:[{id:"minecraft:scale",base:0.0625}]}
ride @e[type=happy_ghast,tag=arnis.lift_seat,distance=..1,sort=nearest,limit=1] mount @s
