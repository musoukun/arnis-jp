# The car, 4.51 above its entity, is passing this floor: the signs count along.
execute at @s positioned ~ ~-4.51 ~ unless entity @e[type=item_display,tag=arnis.lift_car,distance=..0.6] run return 0
scoreboard players operation #l_f arnis = @s arnis.lift_f
execute as @e[type=item_display,tag=arnis.lift_car,distance=..6] if score @s arnis.lift = #l_id arnis run scoreboard players operation @s arnis.lift_f = #l_f arnis
execute as @e[type=item_display,tag=arnis.lift_car,distance=..6] if score @s arnis.lift = #l_id arnis run function arnis:lift_jp/signs
