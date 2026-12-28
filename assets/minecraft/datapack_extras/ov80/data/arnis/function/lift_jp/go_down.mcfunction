scoreboard players set @s arnis.lift_d -1
scoreboard players set @s arnis.lift_s 3
scoreboard players set @s arnis.lift_t 0
data modify entity @s teleport_duration set value 10
scoreboard players set @s arnis.lift_y -99999999
# The ghast's back takes over from the blocks: it is what the riders stand on, on the way down.
execute on passengers if entity @s[type=happy_ghast] run attribute @s minecraft:scale base set 1
function arnis:lift_jp/signs
